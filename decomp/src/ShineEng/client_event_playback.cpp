#include "client_event_playback.h"
#include "player_stats.h"
#include "item_kinds.h"
#include "client_snapshot.h"

extern "C" {
extern NetworkCvar g_cvar_cg_BrassTrail, g_cvar_cg_SmokeTrail, g_cvar_cg_ShowEvents;
extern ModelSnapshot* g_pClient_active_snap;
extern float g_aflThunder_schedule_times[6], g_flLightning_flash_end_time;
extern unsigned char g_abThunder_schedule_volumes[6];
extern int g_nHud_pickup_icon_handle;
char* __cdecl strcpy(char*, const char*);
char* __cdecl strcat(char*, const char*);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
}
extern ShineArray g_soundEntries;
extern void** g_clientEffectors;
struct ClientPrecache {
    int count, handles[256];
};
extern ClientPrecache g_effectorCache;

#define PLAYBACK static_cast<PlaybackGame&>(g_clientEffects)
#define DISPLAY static_cast<PlaybackDisplay*>(g_pIRender3D)
#define CHECK_EFFECT(condition, expression, line) \
    if (!(condition)) g_pEngineHost->ErrorFormatted("Assert: Shine fatal error <%s>. Module: <%s>. Line: %d", \
        expression, "F:\\prejects\\shine2\\ShineDll\\engine\\client\\ClientGame\\CGEffects.cpp", line)

static inline float SignedRandom() {
    return (float)(2.0 * ((rand() & 32767) * (1.0f / 32767) - 0.5));
}
static inline void CopyVector(const float* in, float* out) {
    out[0] = in[0];
    out[1] = in[1];
    out[2] = in[2];
}

void ClientEffects::ClientAddDynamicLight(float* origin, float radius, float* color) {
    PlaybackLights* list = (PlaybackLights*)this;
    if (list->count >= 32) return;
    PlaybackLight* light = &list->lights[list->count];
    list->count = list->maximum = list->count + 1;
    CopyVector(origin, light->origin);
    light->radius = radius;
    CopyVector(color, light->color);
    light->flags = 0;
}

EffectSprite* PlaybackGame::ClientCreateTimedMediaEffect(float* origin, float* delta,
        float radius, float* color, float duration, float start, unsigned flags, int media) {
    EffectSprite* obj = ClientAllocateSpriteObject();
    CHECK_EFFECT(obj, "obj", 30);
    obj->flags = flags;
    obj->radius = radius;
    if (flags & 2)
        obj->baseAngle = (float)(SignedRandom() * 360.0);
    else obj->baseAngle = 0;
    obj->frameTime = -1;
    obj->born = start;
    obj->expires = duration + start;
    obj->inverseDuration = (float)(1.0 / (obj->expires - obj->born));
    CopyVector(color, obj->color);
    obj->color[3] = color[3];
    CopyVector(delta, obj->velocity);
    obj->position[0] = origin[0];
    obj->position[1] = origin[1];
    obj->position[2] = origin[2];
    obj->kind = 0;
    obj->count = g_clientEffects.ClientMediaCollectVariantHandles(media, obj->handles, 16, 1);
    obj->altCount = 0;
    return obj;
}

void ClientSpawnProjectileSmokeTrail(EffectObject* object, WeaponMedia* media) {
    CCObject* obj = (CCObject*)object;
    float point[3], current[3];
    float start = obj->trailTime;
    float t = start;
    g_clientEffects.ClientEvaluateTrajectory(&obj->trajectory, g_flClient_game_time, current);
    int contents = ClientPointContents(current);
    if (obj->trajectory == 1) {
        obj->trailTime = g_flClient_game_time;
        return;
    }
    g_clientEffects.ClientEvaluateTrajectory(&obj->trajectory, obj->trailTime, point);
    int oldContents = ClientPointContents(point);
    if (contents & 0x38) {
        if (contents & oldContents & 0x20)
            g_clientEffects.ClientSpawnSpriteTrailAlongSegment(point, current, media->trailRadius * 0.25f);
        return;
    }
    for (; t <= g_flClient_game_time; t += 0.05f) {
        g_clientEffects.ClientEvaluateTrajectory(&obj->trajectory, t, point);
        if (g_cvar_cg_SmokeTrail.integerValue) {
            float color[4] = {1, 1, 1, 1};
            PLAYBACK.ClientCreateTimedMediaEffect(point, g_vectorOrigin, media->trailRadius,
                color, media->trailTime, t, 0x212, 1);
        }
    }
    obj->trailTime = t;
}

void CCObject::ClientEmitTrajectoryMediaTrail(float, int media) {
    if (!trailTime) trailTime = g_flClient_game_time;
    float t = trailTime, end = g_flClient_game_time;
    for (; t <= end; t += 0.15f) {
        float point[3];
        g_clientEffects.ClientEvaluateTrajectory(&trajectory, t, point);
        float color[4] = {0.988235f, 0.988235f, 0.988235f, 1};
        EffectSprite* sprite = PLAYBACK.ClientCreateTimedMediaEffect(point, g_vectorOrigin,
            20, color, 2, t, 0x612, media);
        sprite->base[2] = point[2];
        sprite->velocity[2] = 50;
    }
    trailTime = t;
}

void CCObject::ClientUpdateTrajectoryTrailEffects(float t) {
    float point[3];
    if (bounceSound == 0x43 && g_cvar_cg_BrassTrail.integerValue) {
        if (!trailTime) trailTime = g_flClient_game_time;
        t = trailTime;
        float end = g_flClient_game_time;
        for (; t <= end; t += 0.06f) {
            g_clientEffects.ClientEvaluateTrajectory(&trajectory, t, point);
            if (g_cvar_cg_SmokeTrail.integerValue) {
                float color[4] = {1, 1, 1, 0.4f};
                PLAYBACK.ClientCreateTimedMediaEffect(point, g_vectorOrigin, 5, color, 0.5f, t, 0x212, 1);
            }
        }
        trailTime = t;
        return;
    }
    if (collisionMark < 0) return;
    if (collisionMark == 0x13) { ClientEmitTrajectoryMediaTrail(t, 0x17); return; }
    if (collisionMark == 0x58) { ClientEmitTrajectoryMediaTrail(t, 0x57); return; }
    if (!trailTime) trailTime = g_flClient_game_time;
    t = trailTime;
    float end = g_flClient_game_time;
    for (; t <= end; t += 0.06f) {
        g_clientEffects.ClientEvaluateTrajectory(&trajectory, t, point);
        if (g_cvar_cg_SmokeTrail.integerValue) {
            float color[4] = {1, 1, 1, 0.4f};
            PLAYBACK.ClientCreateTimedMediaEffect(point, g_vectorOrigin, 30, color, 0.4f, t, 0x242, 0x22);
        }
    }
    trailTime = t;
}

void CCObject::EffectEntityAssignEffector(int index, int client, int instantiate) {
    if (effector) EffectEntityReleaseEffector();
    bounceCount = field3c0 = 0;
    if (!instantiate) {
        if (client) effector = ((PlaybackEffector**)*g_clientEffectors)[index];
        else effector = (PlaybackEffector*)g_effectorCache.handles[index];
        if (effector && (effector->flags & 0x10000) && !(effector->flags & 0x40)) {
            effector->flags |= 0x40;
            g_pEngineHost->PrintFormatted(3, "Effector '%s' not found\n", effector->name);
            effector = 0;
        }
        return;
    } else {
        PlaybackEffector* source;
        if (client) source = ((PlaybackEffector**)*g_clientEffectors)[index];
        else source = (PlaybackEffector*)g_effectorCache.handles[index];
        if (source) {
            if (source->flags & 0x10000) {
                g_pEngineHost->PrintFormatted(3, "Effector '%s' not found\n", source->name);
                effector = 0;
                if (!effectEnd) {
                    float expiry = (float)(g_flClient_game_time + 0.1);
                    effectEnd = expiry;
                }
            } else effector = DISPLAY->Instantiate(source);
        } else effector = 0;
    }
}

void CCObject::EffectEntityAssignEffectorFromMedia(int media, int client, int instantiate) {
    EffectMedia* entry = g_clientEffects.ClientLookupMedia(media, -1, 0, 1);
    CHECK_EFFECT(entry, "Media", 288);
    CHECK_EFFECT(entry->type == 1, "Media->MediaType == eMT_Effector", 289);
    EffectEntityAssignEffector(entry->handle, client, instantiate);
}

void CCObject::EffectEntityAssignStoredEffector(int client) {
    EffectEntityAssignEffector(storedEffector, client, (renderFlags >> 20) & 1);
}

void CCObject::EffectEntityReleaseEffector() {
    if (effector) {
        if (effector->index >= 1536) DISPLAY->Release(effector);
        effector = 0;
    }
}

void CCObject::EffectEntityUpdateEffector(int client) {
    if (!effector) {
        if (client) {
            if (effectStart && effectEnd && g_flClient_game_time > effectEnd) kind = 1;
            return;
        }
    } else if (client && kind <= 1) return;
    if (!effector || !effector->Update(this, g_flClient_game_time)) {
        if (client) kind = 1;
        if (effector && effector->index >= 1536) {
            EffectEntityReleaseEffector();
            renderFlags &= ~0x100000;
        }
    }
}

// The same four-component, by-value assignment used in colors.cpp.
struct ShineColor {
    float r, g, b, a;
    ShineColor() {}
    ShineColor(float r_, float g_, float b_, float a_) : r(r_), g(g_), b(b_), a(a_) {}
    ShineColor operator=(ShineColor& other) {
        r = other.r;
        g = other.g;
        b = other.b;
        a = other.a;
        return *this;
    }
};

struct PlaybackRotation {
    unsigned char fields00[0x2b464];
    float angles[3][3], axes[2][4][3];
};
// The radius-100 path retains a by-value color assignment in the DLL.
// The other two paths unpack directly into components.
static inline ShineColor PackedTint(unsigned rgba) {
    ShineColor color;
    color = ShineColor((rgba & 255) * (1.0f / 255), ((rgba >> 8) & 255) * (1.0f / 255),
        ((rgba >> 16) & 255) * (1.0f / 255), (rgba >> 24) * (1.0f / 255));
    return color;
}
static inline ShineColor UnpackLight(unsigned rgba) {
    ShineColor color;
    color.r = (rgba & 255) * (1.0f / 255);
    color.g = ((rgba >> 8) & 255) * (1.0f / 255);
    color.b = ((rgba >> 16) & 255) * (1.0f / 255);
    color.a = (rgba >> 24) * (1.0f / 255);
    return color;
}

void CCObject::UpdateClientEntityEffectorAndSound(int client) {
    if (storedEffector > 0 && (!effector || storedEffector != effectorIndex)) {
        effectorIndex = (short)storedEffector;
        EffectEntityAssignStoredEffector(client);
    }
    PlaybackRotation& rot = (PlaybackRotation&)g_ClientGame;
    if (renderFlags & 0x1000000) {
        CopyVector(rot.angles[0], angles);
        CopyVector(rot.axes[0][0], transform.axis[0]);
        CopyVector(rot.axes[0][1], transform.axis[1]);
        CopyVector(rot.axes[0][2], transform.axis[2]);
    } else if (renderFlags & 0x2000000) {
        CopyVector(rot.angles[1], angles);
        CopyVector(rot.axes[1][0], transform.axis[0]);
        CopyVector(rot.axes[1][1], transform.axis[1]);
        CopyVector(rot.axes[1][2], transform.axis[2]);
    }

    ShineColor color;
    if (renderFlags & 0x200000) {
        color = PackedTint(field24);
        g_clientEffects.ClientAddDynamicLight(transform.origin, 100, &color.r);
    } else if (renderFlags & 0x400000) {
        color = UnpackLight(field24);
        g_clientEffects.ClientAddDynamicLight(transform.origin, 200, &color.r);
    } else if (renderFlags & 0x800000) {
        color = UnpackLight(field24);
        g_clientEffects.ClientAddDynamicLight(transform.origin, 300, &color.r);
    }
    if (loopSound) {
        if (lightStyle)
            g_effectAudio.SoundDispatchLoadedEntryToBackend(loopSound, -1, objectId, 0xf1,
                transform.origin, 0, 0, 1, lightStyle);
        else
            g_effectAudio.SoundDispatchLoadedEntryToBackend(loopSound, -1, objectId, 0xd1,
                transform.origin, 0, 0, 1, 0);
    }
}

struct PlaybackFrame { int fields00[31], flags; };
void PlaybackGame::ClientUpdateScheduledThunderSounds() {
    ThunderSettings* sky = DISPLAY->GetSkyParameterPtr(7);
    int& flags = ((PlaybackFrame*)&g_effectFrame)->flags;
    int i;
    if (flags & 4) {
        float fraction = rand() * (1.0f / 32767);
        g_flLightning_flash_end_time = time + fraction * 0.5f;
        for (i = 0; i < 6; ++i) if (!g_aflThunder_schedule_times[i]) break;
        if (i != 6) {
            g_aflThunder_schedule_times[i] = time + (sky->maxDelay - sky->minDelay) * sky->distance
                + sky->minDelay;
            int volume = (int)(((sky->maxVolume - sky->minVolume) * (1.0f - sky->distance)
                + sky->minVolume) * 255.0f);
            if (volume < 0) volume = 0;
            else if (volume >= 255) volume = 255;
            g_abThunder_schedule_volumes[i] = (unsigned char)volume;
        }
        flags = (flags & ~4) | 8;
    }
    if (g_flLightning_flash_end_time && time >= g_flLightning_flash_end_time) {
        flags &= ~8;
        g_flLightning_flash_end_time = 0;
    }
    for (i = 0; i < 6; ++i) {
        if (g_aflThunder_schedule_times[i] && time >= g_aflThunder_schedule_times[i]) {
            ClientPlayGlobalSoundByMediaId(-1, 35, g_abThunder_schedule_volumes[i]);
            g_aflThunder_schedule_times[i] = 0;
        }
    }
}

// Separate five-byte tail jump at 0x100089d0.
void PlaybackGame::UpdateThunder() {
    ClientUpdateScheduledThunderSounds();
}

void ClientEffects::ClientPlaySound(int channel, int entity, int media, int volume) {
    CCObject* obj = ((ClientModels*)this)->ClientGetOrCreateObjectByNumber(entity);
    if (!obj) return;
    EffectMedia* entry = ClientLookupMedia(media, -1, 1, 1);
    int flags = 0x81;
    if (volume) flags |= 0x20;
    g_effectAudio.SoundDispatchLoadedEntryToBackend(entry->handle, channel, entity, flags,
        obj->transform.origin, 0, 0, 0, volume);
}

void PlaybackGame::ClientPlayEntitySoundByIndex(int channel, int entity, int sound, int volume) {
    if (sound <= 0) return;
    CCObject* obj = ((ClientModels*)this)->ClientGetOrCreateObjectByNumber(entity);
    if (!obj) return;
    int flags = 0x81;
    if (volume) flags |= 0x20;
    if (g_cvar_cg_ShowEvents.integerValue) {
        char* name = ((char**)g_soundEntries.data)[sound];
        if (name) g_pEngineHost->PrintFormatted(5, "Sound for ind: %s, obj: %i at (%d %d %d)\n",
            name, obj->objectId, (int)obj->transform.origin[0], (int)obj->transform.origin[1],
            (int)obj->transform.origin[2]);
    }
    g_effectAudio.SoundDispatchLoadedEntryToBackend(sound, channel, entity, flags,
        obj->transform.origin, 0, 0, 0, volume);
}

void PlaybackGame::ClientPlayGlobalSoundByMediaId(int channel, int media, int volume) {
    EffectMedia* entry = ClientLookupMedia(media, -1, 1, 1);
    int flags = 0;
    if (volume) flags |= 0x20;
    g_effectAudio.SoundDispatchLoadedEntryToBackend(entry->handle, channel, -1, flags,
        g_vectorOrigin, 0, 0, 0, volume);
}

void CCObject::ClientPlayPlayerModelSound(int channel, int media, int volume) {
    EffectMedia* entry = g_clientEffects.ClientLookupMedia(media, -1, 1, 0);
    EffectModel* playerModel = (*g_modelTable)[model2];
    char path[128];
    if (!_stricmp((char*)playerModel->fields04, "players/ron.smd")) strcpy(path, "player/ron/");
    else if (!_stricmp((char*)playerModel->fields04, "players/baster.smd")) strcpy(path, "player/baster/");
    else if (!_stricmp((char*)playerModel->fields04, "players/lr300.smd")) strcpy(path, "player/lr300/");
    else if (!_stricmp((char*)playerModel->fields04, "players/RD_600M.smd")) strcpy(path, "player/lr300/");
    else if (!_stricmp((char*)playerModel->fields04, "players/cat.smd")) strcpy(path, "player/cat/");
    else if (!_stricmp((char*)playerModel->fields04, "players/kc_301f.smd")) strcpy(path, "player/lr300/");
    else if (!_stricmp((char*)playerModel->fields04, "players/Rock_Ray.smd")) strcpy(path, "player/baster/");
    else if (!_stricmp((char*)playerModel->fields04, "players/fatman.smd")) strcpy(path, "player/ron/");
    else if (!_stricmp((char*)playerModel->fields04, "players/paul.smd")) strcpy(path, "player/baster/");
    else strcpy(path, "player/default/");
    strcat(path, (char*)entry->field00);
    int flags = 1;
    if (volume) flags |= 0x20;
    int index = SoundRegisterAndLoadByName(path, 0);
    g_effectAudio.SoundDispatchLoadedEntryToBackend(index, channel, -1, flags,
        transform.origin, 0, 0, 0, volume);
}

void PlaybackGame::ClientPlayGlobalSoundByIndex(int channel, int sound, int volume) {
    if (sound <= 0) return;
    int flags = 0;
    if (volume) flags |= 0x20;
    g_effectAudio.SoundDispatchLoadedEntryToBackend(sound, channel, -1, flags,
        g_vectorOrigin, 0, 0, 0, volume);
}

void CCObject::ClientDispatchChangedSnapshotEvent() {
    if (kind > 32) {
        if (snapshotEvent > 32) return;
        eventId = kind;
        snapshotEvent = kind;
    } else {
        if (eventId == snapshotEvent) return;
        snapshotEvent = eventId;
        if ((eventId & ~0x300) <= 32) return;
    }
    g_ClientGame.ClientEvaluateTrajectory(&trajectory, g_pClient_active_snap->serverTime, transform.origin);
    g_ClientGame.ClientDispatchSnapshotEvent(this, transform.origin);
}

void ClientClearWeaponMediaCache() {
    for (CItemDef* item = g_items; item->className; ++item) item->worldModelIndex = 0;
}

CItemDef* ClientModels::ClientFindWeaponByCachedMedia(int media) {
    if (!media) return 0;
    for (CItemDef* item = g_items; item->className; ++item) {
        if (!item->worldModel) continue;
        if (!item->worldModelIndex)
            ((ClientEffects*)this)->ClientResolveWeaponMedia((EffectItem*)item);
        if (item->worldModelIndex == media) return item;
    }
    return 0;
}

struct PickupText { int fields00[3]; const char* text; };
static inline const char* PickupLabel(const NameHandle& name) {
    PickupText* entry;
    if (name.index < Localization::overrides.count &&
        (entry = ((PickupText**)Localization::overrides.data)[name.index]) != 0)
        return entry->text;
    return name.Text();
}

void PickupGame::ClientSelectWeaponAndNotify(int index) {
    g_nHud_pickup_icon_handle = g_items[index].iconHandle;
    selectedWeapon = index;
    selectedAt = time;
    notifyAt = time;
    if (g_items[index].displayName)
        g_pEngineHost->PrintFormatted(5, "%s\n", PickupLabel(NameHandle(g_items[index].displayName, 0)));
    if (g_items[index].type == ITEM_WEAPON && player.autoSwitch && player.stats[Stat::Weapon] != index) {
        CCObject* obj = g_ClientGame.ClientGetOrCreateObjectByNumber(player.clientEntityIndex);
        obj->pendingWeapon = (short)index;
        ClientStartWeaponSwitchAnimation(obj);
        g_Temp_weapon_predict_ps.stats[Stat::RequestedWeapon] = player.stats[Stat::RequestedWeapon];
        g_Temp_weapon_predict_ps.pendingWeapon = player.stats[Stat::RequestedWeapon];
        if (obj->objectId == g_nClient_player_entity_num) g_lastFire = 0;
    }
}

// Snapshot event dispatch.
extern "C" {
extern int g_nClient_game_mode, g_lastWeapon, g_clientSounds[];
extern short g_nClientRecoilWeapon;
extern float g_flClient_pending_fall_speed;
extern const char* g_apszSnapshot_event_names[];
float CalculateFallDamageFromSpeed(float, int);
__declspec(dllimport) int __cdecl _strnicmp(const char*, const char*, unsigned);
}
void LookupByteNormalVector(int, float*);
// This cdecl call pushes eventParam too. The configured callee reads only the object.
void ClientPlayWeaponFireEffects(EffectObject*);
typedef void (__cdecl *WeaponFireEvent)(EffectObject*, int);
struct PlaybackMaterial { int fields00[20], hitSound; };
struct PlaybackTrace {
    PlaybackMaterial* ClientTraceHitSurfaceMaterial(float*, float*, float*, float*);
};
#define CHECK_EVENT(condition, expression, line) \
    if (!(condition)) g_pEngineHost->ErrorFormatted("Assert: Shine fatal error <%s>. Module: <%s>. Line: %d", \
        expression, "F:\\prejects\\shine2\\ShineDll\\engine\\client\\ClientGame\\CGEvents.cpp", line)

void ClientModels::ClientDispatchSnapshotEvent(CCObject* obj, float* origin) {
    PlaybackGame* game = (PlaybackGame*)this;
    int number = obj->objectId;
    int event = obj->eventId & ~0x300;
    float normal[3], color[4], radius, angle;
    int mark, flags;
    int drawMark = 0;
    CCObject* target;
    float barrelTint[4], bloodTint[4], oilTint[4], barrel[3];
    if (g_cvar_cg_ShowEvents.integerValue) {
        // The DLL accepts 89 here although the name table ends at ID 88.
        const char* name = event >= 32 && event < 90 ? g_apszSnapshot_event_names[event - 32] : "Unknown";
        g_pEngineHost->PrintFormatted(5, "Event: %i (%s), obj: %i at (%d %d %d)\n",
            event, name, number, (int)obj->transform.origin[0], (int)obj->transform.origin[1],
            (int)obj->transform.origin[2]);
    }
    // Event order and the common mark path determine VC6 branch sharing.
    switch (event) {
    case 32: case 36: case 37: case 43: case 70:
        break;
    case 33:
        drawMark = 1;
        color[0] = color[1] = color[2] = color[3] = 1;
        angle = (rand() & 32767) * (360.0f / 32767);
        radius = 8; mark = 20; flags = 18;
        LookupByteNormalVector(obj->eventParam, normal);
        game->ClientSpawnEffectsAndContentsTrail(obj->origin2, origin, normal);
        break;
    case 34:
        drawMark = 1;
        color[0] = color[1] = color[2] = color[3] = 1;
        angle = (rand() & 32767) * (360.0f / 32767);
        radius = 30; mark = 21; flags = 18;
        LookupByteNormalVector(obj->eventParam, normal);
        game->ClientSpawnEffectObject(4, 0, origin, normal, -1, 0, 1, 0);
        game->ClientSpawnEffectObject(5, 0, origin, normal, -1, 0, 1, 0);
        game->ClientSpawnEffectObject(12, 0, origin, normal, -1, 0, 1, 0);
        game->ClientSpawnRandomizedModelFragments(origin, 5, normal);
        game->ClientPlaySound(-1, number, 62, 0);
        break;
    case 35:
        drawMark = 1;
        color[0] = color[1] = color[2] = color[3] = 1;
        angle = (rand() & 32767) * (360.0f / 32767);
        radius = 50; mark = 21; flags = 18;
        LookupByteNormalVector(obj->eventParam, normal);
        game->ClientSpawnEffectObject(8, 0, origin, normal, -1, 0, 1, 0);
        game->ClientSpawnEffectObject(9, 0, origin, normal, -1, 0, 1, 0);
        game->ClientSpawnRandomizedModelFragments(origin, 8, normal);
        game->ClientPlaySound(-1, number, 60, 0);
        break;
    case 87:
        LookupByteNormalVector(obj->eventParam, normal);
        game->ClientSpawnRandomCurvedSpriteAndMark(obj->origin2, origin, normal);
        break;
    case 40:
        drawMark = 1;
        color[0] = color[1] = color[2] = color[3] = 1;
        angle = (rand() & 32767) * (360.0f / 32767);
        radius = 16; mark = 6; flags = 18;
        LookupByteNormalVector(obj->eventParam, normal);
        game->ClientSpawnSpriteEffectAndSound(origin, normal);
        break;
    case 39:
        drawMark = 1;
        color[0] = color[1] = color[2] = color[3] = 1;
        angle = (rand() & 32767) * (360.0f / 32767);
        radius = 8; mark = 20; flags = 18;
        LookupByteNormalVector(obj->eventParam, normal);
        game->ClientSpawnEffectsAndContentsTrail(obj->origin2, origin, normal);
        break;
    case 83:
        if (obj->eventParam == g_nClient_player_entity_num) {
            (*g_modelTable)[game->view->model]->Attachment(game->view, "BarrelEnd", barrel);
            barrelTint[0] = 0.988235f;
            barrelTint[1] = 0.988235f;
            barrelTint[2] = 0.988235f;
            barrelTint[3] = 1;
            game->ClientCreateSpriteEffect(barrel, 89, 0x8110, 1.5f, -1, 2, barrelTint);
        }
        break;
    case 82:
        LookupByteNormalVector(obj->eventParam, normal);
        game->ClientSpawnEffectObject(86, 0, origin, normal, -1, 0, 1, 0);
        break;
    case 41: {
        int count = obj->eventParam;
        normal[0] = normal[1] = 0;
        normal[2] = 1;
        if (count > 16) count = 16;
        game->ClientSpawnRandomizedModelFragments(origin, count, normal);
        break;
    }
    case 38: {
        (*g_modelTable)[game->view->model]->Attachment(game->view, "BarrelEnd", barrel);
        LookupByteNormalVector(obj->eventParam, normal);
        game->ClientSpawnEffectObject(14, barrel, origin, normal, -1, 0x1000, 1, 0);
        break;
    }
    case 44: {
        if (g_cvar_cg_Blood.integerValue &&
            (obj->eventParam != g_nClient_player_entity_num || g_nClient_third_person)) {
            target = ClientGetOrCreateObjectByNumber(obj->eventParam);
            EffectModel* model = (*g_modelTable)[target->modelIndex];
            int media = _strnicmp((char*)model->fields04, "players/lr300", 13) ? 17 : 98;
            bloodTint[0] = 0.988235f;
            bloodTint[1] = 0.988235f;
            bloodTint[2] = 0.988235f;
            bloodTint[3] = 1;
            EffectSprite* s = PLAYBACK.ClientCreateTimedMediaEffect(origin, g_vectorOrigin,
                20, bloodTint, 1, time, 0x612, media);
            s->base[2] = origin[2];
            s->velocity[2] = 50;
        }
        break;
    }
    // ID 88 is labelled LastEvent; its handler still creates an oil sprite.
    case 88:
        if (g_cvar_cg_Blood.integerValue &&
            (obj->eventParam != g_nClient_player_entity_num || g_nClient_third_person)) {
            oilTint[0] = 0.988235f;
            oilTint[1] = 0.988235f;
            oilTint[2] = 0.988235f;
            oilTint[3] = 1;
            EffectSprite* s = PLAYBACK.ClientCreateTimedMediaEffect(origin, g_vectorOrigin,
                20, oilTint, 1, time, 0x612, 98);
            s->base[2] = origin[2];
            s->velocity[2] = 50;
        }
        break;
    case 46: {
        if (g_cvar_cg_Blood.integerValue) {
            LookupByteNormalVector(obj->eventParam, normal);
            EffectModel* model = (*g_modelTable)[obj->modelIndex];
            game->ClientSpawnVectorSpriteEffect(origin, normal,
                _strnicmp((char*)model->fields04, "players/lr300", 13) ? 18 : 99);
        }
        break;
    }
    case 45: {
        if (!g_cvar_cg_Blood.integerValue) break;
        drawMark = 1;
        color[0] = 1; color[1] = 1; color[2] = 1; color[3] = 1;
        angle = (rand() & 32767) * (360.0f / 32767);
        radius = (float)(rand() % 20 + 10);
        flags = 3;
        target = ClientGetOrCreateObjectByNumber(obj->fielda8);
        EffectModel* model = (*g_modelTable)[target->modelIndex];
        mark = _strnicmp((char*)model->fields04, "players/lr300", 13) ? 19 : 88;
        break;
    }
    // Oil mark. No corresponding name pointer exists.
    case 89:
        if (!g_cvar_cg_Blood.integerValue) break;
        drawMark = 1;
        color[0] = 1; color[1] = 1; color[2] = 1; color[3] = 1;
        angle = (rand() & 32767) * (360.0f / 32767);
        radius = (float)(rand() % 20 + 10);
        flags = 3;
        ClientGetOrCreateObjectByNumber(obj->fielda8);
        mark = 88;
        break;
    case 47:
        game->ClientSpawnPlayerGibs(origin, obj->eventParam);
        break;
    case 67:
        obj->ClientPlayPlayerModelSound(-1, 59, 0);
        ClientStartPlayerDeathAnimation(obj, obj->eventParam);
        break;
    case 65:
        ClientStartObjectDeathAnimation(obj, obj->eventParam);
        break;
    case 53: {
        // Keep the separately rounded speed and landing temporaries for VC6.
        float rawSpeed = (float)(obj->eventParam * 10.0);
        float speed = rawSpeed;
        float damage = CalculateFallDamageFromSpeed(speed, g_nClient_game_mode != 1);
        if (number == player.clientEntityIndex) {
            float landing = speed;
            g_flClient_pending_fall_speed = landing;
        }
        if (damage > 10) game->ClientPlaySound(-1, number, 47, 0);
        else if (damage > 7) game->ClientPlaySound(-1, number, 46, 0);
        if (speed > 200) {
            float start[3], end[3];
            start[0] = obj->transform.origin[0];
            start[1] = obj->transform.origin[1];
            start[2] = obj->transform.origin[2];
            start[2] += 20;
            CopyVector(start, end);
            end[2] -= 120;
            float mins[3] = {-16, -16, 0}, maxs[3] = {16, 16, 64};
            PlaybackMaterial* material = ((PlaybackTrace*)obj)->ClientTraceHitSurfaceMaterial(start, end, mins, maxs);
            if (material) {
                int sound = material->hitSound;
                float volume = (float)(speed * 0.0015 + 0.2);
                if (volume < 0) volume = 0;
                else if (volume >= 1) volume = 1;
                if (sound > 0) ((SnapshotAudio&)g_effectAudio).SoundDispatchLoadedEntryToBackend(
                    sound, 0, obj->objectId, 35, obj->transform.origin, g_vectorOrigin, g_vectorOrigin, 0,
                    (int)(volume * 255));
            }
        }
        break;
    }
    case 61: game->ClientPlaySound(-1, number, 53, 0); break;
    case 68:
        obj->ClientPlayPlayerModelSound(-1, 48, 0);
        obj->animFlags |= 8;
        break;
    case 69: ClientResetObjectAnimationAndEffects(ClientGetOrCreateObjectByNumber(obj->eventParam)); break;
    case 48: game->ClientPlaySound(-1, number, 49, 0); break;
    case 51: game->ClientPlaySound(-1, number, 50, 0); break;
    case 50: game->ClientPlaySound(-1, number, 51, 0); break;
    case 49: game->ClientPlaySound(-1, number, 52, 0); break;
    case ITEM_PICKUP: {
        int item = obj->eventParam;
        if (item >= 0 && item < 256) {
            game->ClientPlayEntitySoundByIndex(-1, number, g_items[item].soundIndex, 0);
            if (number == game->playerId) ((PickupGame*)this)->ClientSelectWeaponAndNotify(item);
        }
        break;
    }
    case 62: game->ClientPlayEntitySoundByIndex(-1, number, g_clientSounds[obj->eventParam], obj->lightStyle); break;
    case 63: game->ClientPlayGlobalSoundByIndex(-1, g_clientSounds[obj->eventParam], obj->lightStyle); break;
    case 64:
        if (number != snapshot->ps.clientEntityIndex) ClientPlayThresholdedPainSound(obj, obj->eventParam);
        break;
    case 72:
        ((WeaponFireEvent)ClientPlayWeaponFireEffects)((EffectObject*)obj, obj->eventParam);
        if (obj->objectId == g_nClient_player_entity_num) {
            g_lastFire = g_flClient_game_time;
            g_lastWeapon = obj->weapon;
        }
        break;
    case 73: game->ClientSpawnDirectionalMovingEffectObjects((EffectObject*)obj); break;
    case 66: game->ClientSpawnEffectObject(76, 0, origin, 0, -1, 0, 1, 0); break;
    case 74: g_nClientRecoilWeapon = 1; break;
    case 75: g_nClientRecoilWeapon = 2; break;
    case 76: g_nClientRecoilWeapon = 3; break;
    case 77: g_nClientRecoilWeapon = 4; break;
    case 78: g_nClientRecoilWeapon = 5; break;
    case 79: g_nClientRecoilWeapon = 6; break;
    case 80: g_nClientRecoilWeapon = 7; break;
    case 81: g_nClientRecoilWeapon = 8; break;
    case 84:
        if (g_sClient_predicted_ps.persistent[1] == obj->eventParam) PLAYBACK.ClientPlayGlobalSoundByMediaId(-1, 90, 0);
        else if (obj->eventParam == 1) PLAYBACK.ClientPlayGlobalSoundByMediaId(-1, 91, 0);
        else if (obj->eventParam == 2) PLAYBACK.ClientPlayGlobalSoundByMediaId(-1, 92, 0);
        break;
    case 85:
        if (g_sClient_predicted_ps.persistent[1] == obj->eventParam) PLAYBACK.ClientPlayGlobalSoundByMediaId(-1, 93, 0);
        else if (obj->eventParam == 1) PLAYBACK.ClientPlayGlobalSoundByMediaId(-1, 94, 0);
        else if (obj->eventParam == 2) PLAYBACK.ClientPlayGlobalSoundByMediaId(-1, 95, 0);
        break;
    case 86:
        if (!obj->eventParam) obj->ClientPlayPlayerModelSound(-1, 96, 0);
        else obj->ClientPlayPlayerModelSound(-1, 97, 0);
        break;
    default:
        g_pEngineHost->PrintFormatted(3, "Unknown SnapEvent type %d\n", event);
        return;
    }
    if (drawMark) {
        EffectMedia* entry = game->ClientLookupMedia(mark, -1, 1, 1);
        CHECK_EVENT(entry, "Media", 691);
        CHECK_EVENT(entry->type == 1, "Media->MediaType == eMT_Effector", 692);
        LookupByteNormalVector(obj->eventParam, normal);
        game->ClientProjectSurfaceMark(entry->handle, origin, normal, angle, color, flags, radius, 0);
        return;
    }
}
