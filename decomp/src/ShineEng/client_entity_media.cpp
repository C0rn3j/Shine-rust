#include "client_entity_media.h"

void ClientEffects::ClientResolveWeaponMedia(EffectItem* item) {
    CItemDef* def = (CItemDef*)item;
    def->worldModelIndex = ResolveClientMediaModelResource(def->worldModel);
    if (!def->worldModelIndex) def->worldModelIndex = -1;
    def->viewModelIndex = ResolveClientMediaModelResource(def->firstPersonModel);
    if (!def->viewModelIndex) def->viewModelIndex = -1;
    def->handsIndex = ResolveClientMediaModelResource(def->thirdPersonHands);
    def->soundIndex = ClientLoadSoundIfNamed(def->pickupSound);
    if (!def->soundIndex) def->soundIndex = -1;
    def->iconHandle = ResolveRendererAssetHandle(def->icon);
}

void __fastcall ClientQueueWeaponMediaObject(EffectObject* obj) {
    if (!obj->model && obj->savedModel > 0) obj->model = (unsigned char)obj->savedModel;
    CItemDef* item = g_ClientGame.ClientFindWeaponByCachedMedia(obj->model);
    if (!item) return;
    if (g_cvar_cg_IconItems.integerValue && item->iconHandle) {
        obj->savedModel = obj->model;
        obj->model = 0;
        obj->storedEffector = item->iconHandle;
        obj->UpdateClientEntityEffectorAndSound(1);
        ClientQueueObjectUpTo1024(obj);
        return;
    }
    obj->storedEffector = 0;
    obj->effector = 0;
    ClientQueueObjectUpTo1024(obj);
}

struct PooledEffect : EffectObject {
    void* operator new(unsigned size) {
        void* memory = g_pMemoryAllocator->Allocate(size, (unsigned)"new CCObject");
        memset(memory, 0, size);
        return memory;
    }
    PooledEffect() {
        memset(&pose, 0, sizeof(pose));
        flags350 = 0;
        field358 = 0;
        effector = 0;
    }
};

EffectObject* ClientEffects::ClientAllocateOrReuseObject() {
    ClientEntityMedia* game = (ClientEntityMedia*)this;
    for (int i = 0; i < 1024; ++i) {
        EffectObject* obj = game->visible[i];
        if (!obj) game->visible[i] = obj = new PooledEffect;
        if (obj->kind > 1) continue;
        obj->updatedAt = time;
        obj->born = obj->expires = 0;
        if (obj->flags & 0x100000) EffectEntityReleaseEffector(obj);
        float (*axis)[3] = obj->pose.axis;
        axis[0][0] = 1;
        axis[0][1] = 0;
        axis[0][2] = 0;
        axis[1][0] = 0;
        axis[1][1] = 1;
        axis[1][2] = 0;
        axis[2][0] = 0;
        axis[2][1] = 0;
        axis[2][2] = 1;
        obj->model = 0;
        obj->flags = 0;
        obj->field3cc = 0;
        obj->storedEffector = 0;
        obj->effector = 0;
        obj->bounces = obj->field3c0 = obj->field3c4 = obj->savedModel = 0;
        return obj;
    }
    return 0;
}

static inline void CopyPoint(float*, const float*);

EffectObject* ClientEntityMedia::ClientSpawnEffectObject(int media, float* from, float* origin,
        float* normal, int variant, int effects, int fullbright, int owner) {
    if ((effects & 0x2000) && !ClientIsPointInVisibleCluster(origin)) return 0;
    EffectObject* obj = ((ClientEffects*)this)->ClientAllocateOrReuseObject();
    if (!obj) return 0;
    obj->born = time;
    obj->kind = 9;
    obj->effects = effects;
    CopyPoint(obj->pose.origin, origin);
    obj->effector = 0;
    if (fullbright) obj->flags = 0x100000;
    else obj->flags = 0;
    if (effects & 0x10) {
        float dir[3], reflected[3];
        dir[0] = origin[0] - from[0];
        dir[1] = origin[1] - from[1];
        dir[2] = origin[2] - from[2];
        float len = (float)sqrt(dir[0]*dir[0] + dir[1]*dir[1] + dir[2]*dir[2]);
        if (len) {
            len = 1 / len;
            dir[0] *= len;
            dir[1] *= len;
            dir[2] *= len;
        }
        g_playerMoveLocals.ClipVelocityVector(dir, normal, reflected, 2);
        VectorToEulerAngles(reflected, obj->renderAngles);
    } else if (effects & 0x20) {
        VectorToEulerAngles(normal, obj->renderAngles);
    } else {
        obj->renderAngles[0] = obj->renderAngles[1] = obj->renderAngles[2] = 0;
    }
    if ((effects & 0x10000) && normal) {
        obj->pose.origin[0] = origin[0] + 8 * normal[0];
        obj->pose.origin[1] = origin[1] + 8 * normal[1];
        obj->pose.origin[2] = origin[2] + 8 * normal[2];
    }
    if (effects & 0x100) {
        obj->expires = time + 4;
        obj->lightColor = 0xffffffff;
    }
    if (effects & 0x1000) CopyPoint(obj->origin2, from);
    if (owner == playerId) obj->ownerView = view;
    else obj->ownerView = 0;
    obj->storedEffector = ClientMediaGetVariant(media, variant, 1, 1)->handle;
    obj->decay = (float)(1.0 / (obj->expires - obj->born));
    return obj;
}

void ClientEntityMedia::ClientProcessVisibleSnapshotObjects() {
    for (int i = 0; i < 1024; ++i) {
        EffectObject* obj = visible[i];
        if (!obj || obj->kind < 1) break;
        if (obj->kind == 1) continue;
        if ((obj->effects & 0x4000) && !ClientIsPointInVisibleCluster(obj->pose.origin)) continue;
        ClientDispatchChangedSnapshotEvent(obj);
        obj->ClientUpdateAndQueueSnapshotObject(1);
    }
}

static inline void ClearFrames(ShineArray& frames) {
    if (frames.data) {
        g_pMemoryAllocator->Free(frames.data);
        frames.data = 0;
    }
    frames.count = frames.capacity = 0;
}

void CClientGame::CopyFloatVectorArray(CLightStyle* src, CLightStyle* dst) {
    dst->currentRgba[0] = dst->currentRgba[1] = dst->currentRgba[2] = 0;
    ShineArray& dstFrames = dst->frames;
    int i = 0;
    ClearFrames(dstFrames);
    int size = src->frames.count;
    dstFrames.data = 0;
    dstFrames.count = size;
    dstFrames.capacity = size;
    dstFrames.data = g_pMemoryAllocator->Reallocate(0, size * sizeof(EffectTint), (unsigned)"TArray");
    for (; i < src->frames.count; ++i) {
        EffectTint* color = &((EffectTint*)src->frames.data)[i];
        EffectTint* target = &((EffectTint*)dstFrames.data)[i];
        target->value[0] = color->value[0];
        target->value[1] = color->value[1];
        target->value[2] = color->value[2];
        target->value[3] = color->value[3];
    }
    dst->fadeOwner = 0;
}

static inline float FadeFactor(LightFade* owner, float time) {
    if (!owner->start || time + 0.01 < owner->start || owner->end <= time) return -1;
    if (time - owner->start < 0.25) return 1 - (time - owner->start) * 4;
    if (owner->end - time < 1) return 1 - (owner->end - time);
    return 0;
}

void ClientEntityMedia::ClientUpdateAnimatedColorTable() {
    int tick = (int)(time * 10);
    if (tick == colorTick) return;
    colorTick = tick;
    for (int i = 0; i < 256; ++i) {
        AnimatedStyle* style = &((AnimatedStyle*)styles)[i];
        int n = style->count;
        if (!n) continue;
        if (n == 1) {
            EffectTint& src = style->frames[0];
            style->current.value[0] = src.value[0];
            style->current.value[1] = src.value[1];
            style->current.value[2] = src.value[2];
            style->current.value[3] = src.value[3];
        } else {
            EffectTint& src = style->frames[tick % n];
            style->current.value[0] = src.value[0];
            style->current.value[1] = src.value[1];
            style->current.value[2] = src.value[2];
            style->current.value[3] = src.value[3];
        }
        if (style->fadeOwner) {
            float scale = FadeFactor(style->fadeOwner, time);
            if (scale == -1) style->fadeOwner = 0;
            else {
                style->current.value[0] *= scale;
                style->current.value[1] *= scale;
                style->current.value[2] *= scale;
            }
        }
        colors[i].value[0] = style->current.value[0];
        colors[i].value[1] = style->current.value[1];
        colors[i].value[2] = style->current.value[2];
        colors[i].value[3] = style->current.value[3];
    }
}

void ClientEntityMedia::ClientCopyGlobalVectorArrayRecords() {
    for (int i = 0; i < 256; ++i) styles[i] = g_defaultLightStyles[i];
}

void ClientEntityMedia::ClientInitializeMarkObjectPool() {
    memset(marks, 0, sizeof(marks));
    SurfaceMark* m = freeMarks = marks;
    SurfaceMark* head = (SurfaceMark*)&active;
    head->previous = head->next = head;
    for (int i = 0; i < 199; ++i, ++m) m->next = m + 1;
}

void ClientEntityMedia::ClientFreeMarkObject(SurfaceMark* mark) {
    if (!mark->previous) g_pEngineHost->ErrorFormatted("CClientGame::mfFreeMarkObj: not active");
    mark->next->previous = mark->previous;
    mark->previous->next = mark->next;
    mark->next = freeMarks;
    freeMarks = mark;
}

SurfaceMark* ClientEntityMedia::ClientAllocateMarkObject() {
    SurfaceMark* mark = freeMarks;
    if (!mark) {
        SurfaceMark* old = active.next;
        int batch = old->batch;
        do {
            SurfaceMark* next = old->next;
            ClientFreeMarkObject(old);
            old = next;
        } while (old->batch == batch);
        mark = freeMarks;
    }
    freeMarks = mark->next;
    memset(mark, 0, sizeof(*mark));
    mark->next = (SurfaceMark*)&active;
    mark->previous = active.previous;
    mark->previous->next = mark;
    mark->next->previous = mark;
    return mark;
}

// Rebuild the square root using the engine mantissa table and half the exponent.
static inline float ApproxDistance(float x, float y, float z) {
    float square = x*x + y*y + z*z;
    unsigned bits = *(unsigned*)&square;
    if (!bits) return 0;
    bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
        ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
    return *(float*)&bits;
}

void ClientEntityMedia::ClientTriggerSurfaceEffectAtPoint(SurfaceHit* hit, float* position, float radius) {
    float origin[3];
    SurfaceDescriptor* surface = hit->surface;
    if (surface->type != 1 || surface->frame == g_nEngine_frame_counter) return;
    SurfaceEffect* effect = hit->effect;
    if (!effect || !surface->link || !effect->descriptor || effect->descriptor->type != 12 ||
        (effect->flags & 32)) return;
    MediaSurfaceTables* tables = (MediaSurfaceTables*)g_worldCollision.bsp->fields178;
    SurfaceLink* link = &tables->links[surface->link];
    LightFade* fade = link->owner;
    if (!fade->start || time < fade->start || fade->end <= time) {
        origin[0] = link->object->pose.origin[0];
        origin[1] = link->object->pose.origin[1];
        origin[2] = link->object->pose.origin[2];
        float x = origin[0] - position[0], y = origin[1] - position[1], z = origin[2] - position[2];
        if (ApproxDistance(x, y, z) < radius * 2) {
            surface->frame = g_nEngine_frame_counter;
            fade->start = time;
            fade->end = time + 20;
            if (fade->style >= 0) styles[fade->style].fadeOwner = fade;
            ClientSpawnEffectObject(16, 0, origin, fade->normal, -1, 0x120, 1, 0);
        }
    }
}

static inline float NormalizeDirection(const float* in, float* out) {
    float x = in[0], y = in[1], z = in[2];
    float squared = z*z;
    squared += y*y;
    squared += x*x;
    float length = (float)sqrt(squared);
    if (!length) {
        out[0] = out[1] = out[2] = 0;
        return 0;
    }
    float scale = (float)(1.0 / length);
    out[0] = scale * in[0];
    out[1] = scale * in[1];
    out[2] = scale * in[2];
    return length;
}

#define MEDIA_ASSERT(test, text, line) \
    if (!(test)) g_pEngineHost->ErrorFormatted("Assert: Shine fatal error <%s>. Module: <%s>. Line: %d", \
        text, "F:\\prejects\\shine2\\ShineDll\\engine\\client\\ClientGame\\CGMedia.cpp", line)

ClientMediaVariant* ClientEntityMedia::ClientMediaGetVariant(int media, int index, int required, int load) {
    MEDIA_ASSERT(media >= 0, "media >= 0", 23);
    MEDIA_ASSERT(media < 101, "media < MAX_CLMEDIA", 24);
    int n = groups[media]->count;
    MEDIA_ASSERT(n > 0, "n > 0", 30);
    int selected;
    if (index < 0) selected = rand() % n;
    else {
        if (index >= n) {
            g_pEngineHost->PrintFormatted(3, "media num (%d) > numMedias (%d)", index, n);
            index %= n;
        }
        selected = index;
    }
    ClientMediaVariant* entry = &groups[media][selected];
    if (!entry->handle && load) {
        if (required) g_pEngineHost->ErrorFormatted("Media '%s' not precached", entry->name);
        ClientMediaPrecacheEntry(entry);
    }
    return entry;
}

int ClientEffects::ClientMediaCollectVariantHandles(int media, short* out, int limit, int required) {
    MEDIA_ASSERT(media >= 0, "media >= 0", 56);
    MEDIA_ASSERT(media < 101, "media < MAX_CLMEDIA", 57);
    ClientEntityMedia* game = (ClientEntityMedia*)this;
    int n = 0;
    for (ClientMediaVariant* entry = game->groups[media]; entry->name; ++entry) {
        // The list receives the current handle even if the following call loads it.
        out[n++] = (short)entry->handle;
        if (!entry->handle) {
            if (required) g_pEngineHost->ErrorFormatted("Media '%s' not precached", entry->name);
            game->ClientMediaPrecacheEntry(entry);
        }
        if (n == limit) break;
    }
    MEDIA_ASSERT(n > 0, "n > 0", 74);
    return n;
}

void ClientEntityMedia::ClientMediaPrecacheEntry(ClientMediaVariant* entry) {
    MEDIA_ASSERT(entry, "MediaHandle", 81);
    MEDIA_ASSERT(entry->name, "MediaHandle->Name", 82);
    char name[128];
    char* extension = entry->name;
    int len = strlen(extension) - 4;
    MEDIA_ASSERT(len > 0, "len > 0", 87);
    extension += len;
    strncpy(name, entry->name, len);
    name[len] = 0;
    if (!_stricmp(extension, ".ses")) {
        entry->handle = g_pIRender3D->LoadEffector(name, -1, 3, 0)->handle;
        entry->MediaType = 1;
    } else if (!_stricmp(extension, ".smd")) {
        EffectModel* model = g_pIRender3D->LoadModel(entry->name, 1);
        if (!model) entry->handle = 0;
        else entry->handle = model->handle;
        entry->MediaType = 3;
    } else if (!_stricmp(extension, ".wav")) {
        entry->handle = SoundRegisterAndLoadByName(entry->name, 0);
        entry->MediaType = 2;
    } else {
        g_pEngineHost->PrintFormatted(5, "Unknown media type '%s' (ignoring)\n", entry->name);
    }
}

void ClientEntityMedia::ClientMediaRegisterGroup(ClientMediaVariant* entries, int media, int precache) {
    MEDIA_ASSERT(media >= 0, "media >= 0", 119);
    MEDIA_ASSERT(media < 101, "media < MAX_CLMEDIA", 120);
    MEDIA_ASSERT(entries, "MediaHandle", 121);
    MEDIA_ASSERT(entries->name, "MediaHandle->Name", 122);
    groups[media] = entries;
    int n = 0;
    ClientMediaVariant* p;
    for (p = entries; p->name; ++p) ++n;
    for (p = entries; p->name; ++p) p->count = n--;
    if (precache)
        for (p = entries; p->name; ++p) ClientMediaPrecacheEntry(p);
}
#undef MEDIA_ASSERT

struct MediaLabel { int fields00[3]; const char* text; };
static inline const char* MediaText(NameHandle name) {
    MediaLabel* entry;
    if (name.index < Localization::overrides.count &&
        (entry = ((MediaLabel**)Localization::overrides.data)[name.index]) != 0)
        return entry->text;
    return name.Text();
}

void ClientEntityMedia::ClientPrecacheGameMedia() {
    if (g_pIRender3D && g_pIRender3D->IsReady()) {
        g_appScreen.ClientSetAndDrawLoadingText(MediaText(NameHandle("PrecacheGameMedia", 0)),
                                               13, 1, -1, g_loadingProgress);
        ClientMediaRegisterGroup(g_media0_targetspot_mrk, 0, 1);
        ClientMediaRegisterGroup(g_media1_SmokeGrey0_sp, 1, 1);
        ClientMediaRegisterGroup(g_media2_SmokeGrey0, 2, 1);
        ClientMediaRegisterGroup(g_media3_PartGrey0, 3, 1);
        ClientMediaRegisterGroup(g_media4_partExplGrenFire0, 4, 1);
        ClientMediaRegisterGroup(g_media5_partExplGrenSmoke0, 5, 1);
        ClientMediaRegisterGroup(g_media12_partExplGrenSpark0, 12, 1);
        ClientMediaRegisterGroup(g_media7_partExplRocket0, 7, 1);
        ClientMediaRegisterGroup(g_media8_partExplRocketSpark0, 8, 1);
        ClientMediaRegisterGroup(g_media9_ExpN01, 9, 1);
        ClientMediaRegisterGroup(g_media10_polyBeamBlaster0, 10, 1);
        ClientMediaRegisterGroup(g_media13_ExpBlaster0, 13, 1);
        ClientMediaRegisterGroup(g_media11_polyBeamMgun0, 11, 1);
        ClientMediaRegisterGroup(g_media14_polyBeamSonic0, 14, 1);
        ClientMediaRegisterGroup(g_media14_polyBeamSonic0, 14, 1);
        ClientMediaRegisterGroup(g_media15_ExpSonic0, 15, 1);
        ClientMediaRegisterGroup(g_media17_polyBloodExplode1, 17, 1);
        ClientMediaRegisterGroup(g_media98_polyOilExplode1, 98, 1);
        ClientMediaRegisterGroup(g_media18_markBloodFlow0, 18, 1);
        ClientMediaRegisterGroup(g_media99_markOilFlow0, 99, 1);
        ClientMediaRegisterGroup(g_media19_BloodMark0, 19, 1);
        ClientMediaRegisterGroup(g_media88_OilMark0, 88, 1);
        ClientMediaRegisterGroup(g_media22_ScreenBlood0, 22, 1);
        ClientMediaRegisterGroup(g_media23_BloodTrail0, 23, 1);
        ClientMediaRegisterGroup(g_media87_BloodTrail1, 87, 1);
        ClientMediaRegisterGroup(g_media20_bullet_mrk, 20, 1);
        ClientMediaRegisterGroup(g_media21_burn_med_mrk, 21, 1);
        ClientMediaRegisterGroup(g_media16_partBreak0, 16, 1);
        ClientMediaRegisterGroup(g_media24_gib1, 24, 1);
        ClientMediaRegisterGroup(g_media26_gib9, 26, 1);
        ClientMediaRegisterGroup(g_media27_gib4, 27, 1);
        ClientMediaRegisterGroup(g_media25_gib2, 25, 1);
        ClientMediaRegisterGroup(g_media28_gib3, 28, 1);
        ClientMediaRegisterGroup(g_media84_gib5, 84, 1);
        ClientMediaRegisterGroup(g_media78_head, 78, 1);
        ClientMediaRegisterGroup(g_media80_hand, 80, 1);
        ClientMediaRegisterGroup(g_media81_leg, 81, 1);
        ClientMediaRegisterGroup(g_media79_body, 79, 1);
        ClientMediaRegisterGroup(g_media82_elbow, 82, 1);
        ClientMediaRegisterGroup(g_media83_shoulder, 83, 1);
        ClientMediaRegisterGroup(g_media29_redflag, 29, 1);
        ClientMediaRegisterGroup(g_media30_blueflag, 30, 1);
        ClientMediaRegisterGroup(g_media32_GrenadeDebris, 32, 1);
        ClientMediaRegisterGroup(g_media33_gib_sound, 33, 1);
        ClientMediaRegisterGroup(g_media34_smtrail1_sp, 34, 1);
        ClientMediaRegisterGroup(g_media35_dsThund1, 35, 1);
        ClientMediaRegisterGroup(g_media36_StepWade, 36, 1);
        ClientMediaRegisterGroup(g_media37_StepSlosh, 37, 1);
        ClientMediaRegisterGroup(g_media38_StepLadder, 38, 1);
        ClientMediaRegisterGroup(g_media39_waterBubble0, 39, 1);
        ClientMediaRegisterGroup(g_media40_HBExpWave, 40, 1);
        ClientMediaRegisterGroup(g_media41_HBExp1, 41, 1);
        ClientMediaRegisterGroup(g_media42_HBExp2, 42, 1);
        ClientMediaRegisterGroup(g_media43_HBFly, 43, 1);
        ClientMediaRegisterGroup(g_media44_HBBeam2, 44, 1);
        ClientMediaRegisterGroup(g_media53_jumppad_1, 53, 1);
        ClientMediaRegisterGroup(g_media48_jump, 48, 0);
        ClientMediaRegisterGroup(g_media45_sand_jump, 45, 1);
        ClientMediaRegisterGroup(g_media46_pain_8, 46, 1);
        ClientMediaRegisterGroup(g_media47_pain_1, 47, 1);
        ClientMediaRegisterGroup(g_media49_water_in, 49, 1);
        ClientMediaRegisterGroup(g_media50_water_out, 50, 1);
        ClientMediaRegisterGroup(g_media51_water_un, 51, 1);
        ClientMediaRegisterGroup(g_media52_gasp, 52, 1);
        ClientMediaRegisterGroup(g_media55_pain25, 55, 0);
        ClientMediaRegisterGroup(g_media56_pain50, 56, 0);
        ClientMediaRegisterGroup(g_media57_pain75, 57, 0);
        ClientMediaRegisterGroup(g_media58_pain100, 58, 0);
        ClientMediaRegisterGroup(g_media59_death1, 59, 0);
        ClientMediaRegisterGroup(g_media54_spawn, 54, 1);
        ClientMediaRegisterGroup(g_media60_rl_expl_2, 60, 1);
        ClientMediaRegisterGroup(g_media62_expl, 62, 1);
        ClientMediaRegisterGroup(g_media61_player_underwater, 61, 1);
        ClientMediaRegisterGroup(g_media63_WakeMark, 63, 1);
        ClientMediaRegisterGroup(g_media64_ShadowMark, 64, 1);
        ClientMediaRegisterGroup(g_media65_ShockWave, 65, 1);
        ClientMediaRegisterGroup(g_media66_Cartridge, 66, 1);
        ClientMediaRegisterGroup(g_media67_brass, 67, 1);
        ClientMediaRegisterGroup(g_media68_expl, 68, 1);
        ClientMediaRegisterGroup(g_media69_PlSprUnconnect, 69, 1);
        ClientMediaRegisterGroup(g_media70_PlSprInMenu, 70, 1);
        ClientMediaRegisterGroup(g_media71_PlSprInConsole, 71, 1);
        ClientMediaRegisterGroup(g_media72_PlSprTalk, 72, 1);
        ClientMediaRegisterGroup(g_media73_PlSprPause, 73, 1);
        ClientMediaRegisterGroup(g_media74_PlSprFriend, 74, 1);
        ClientMediaRegisterGroup(g_media6_HB_Mark, 6, 1);
        ClientMediaRegisterGroup(g_media75_player_spawn, 75, 1);
        ClientMediaRegisterGroup(g_media76_tele_out, 76, 1);
        ClientMediaRegisterGroup(g_media77_HBfly_trail, 77, 1);
        ClientMediaRegisterGroup(g_media85_SonicProjectile, 85, 1);
        ClientMediaRegisterGroup(g_media86_SonicCloud, 86, 1);
        ClientMediaRegisterGroup(g_media89_SonicPreShot, 89, 1);
        ClientMediaRegisterGroup(g_media90_weretflag, 90, 1);
        ClientMediaRegisterGroup(g_media92_redretflag, 92, 1);
        ClientMediaRegisterGroup(g_media91_blueretflag, 91, 1);
        ClientMediaRegisterGroup(g_media93_wecapflag, 93, 1);
        ClientMediaRegisterGroup(g_media95_redcap, 95, 1);
        ClientMediaRegisterGroup(g_media94_bluecap, 94, 1);
        ClientMediaRegisterGroup(g_media96_drown, 96, 0);
        ClientMediaRegisterGroup(g_media97_gurp1, 97, 0);
        ClientMediaRegisterGroup(g_media100_PulserRibbon, 100, 1);
    }
}

void ClientEntityMedia::ClientUpdateViewWorldLeafAndAxes() {
    SHINE_GUARD("CClientGame::mfSetSceneNode") {
        g_viewFrame.leaf = g_worldCollision.WorldFindPointLeaf(g_viewFrame.origin);
        g_viewFrame.area = g_worldCollision.WorldGetLeafArea(g_viewFrame.leaf);
        g_viewFrame.cluster = g_worldCollision.WorldGetLeafCluster(g_viewFrame.leaf);
        g_viewFrame.contents = ClientPointContentsWithLeaf(g_viewFrame.origin, g_viewFrame.leaf);
        g_viewFrame.environment = ClientGetSoundEnvironmentAtPoint(g_viewFrame.origin, g_viewFrame.leaf);
        EngineSlvBspCollisionFields* bsp = g_worldCollision.bsp;
        MediaClusterMethods* methods = (MediaClusterMethods*)bsp->vtable;
        g_viewFrame.visibility = (bsp->*methods->clusterPhs)(g_viewFrame.cluster);
        g_worldCollision.WorldCollectViewLeafClusters(g_viewFrame.origin);
        AnglesToForwardRightUpVectors(g_viewFrame.angles, g_viewFrame.axis[0],
                                      g_viewFrame.axis[1], g_viewFrame.axis[2]);
        g_viewFrame.axis[1][0] = g_vectorOrigin[0] - g_viewFrame.axis[1][0];
        g_viewFrame.axis[1][1] = g_vectorOrigin[1] - g_viewFrame.axis[1][1];
        g_viewFrame.axis[1][2] = g_vectorOrigin[2] - g_viewFrame.axis[1][2];
    } SHINE_UNGUARD
}

int ClientEntityMedia::ClientIsPointInVisibleCluster(float* point) {
    int cluster = g_worldCollision.WorldGetLeafCluster(g_worldCollision.WorldFindPointLeaf(point));
    return (g_worldCollision.fatPvs[cluster >> 3] & (unsigned char)(1 << (cluster & 7))) != 0;
}

int ClientEntityMedia::ClientIsClusterMarkedVisible(int cluster) {
    return (g_worldCollision.fatPvs[cluster >> 3] & (unsigned char)(1 << (cluster & 7))) != 0;
}

void __fastcall ClientQueueObjectUpTo1024(EffectObject* object) {
    int count = g_entityMedia.sceneCount;
    if (count < 1024) {
        g_entityMedia.scene[count++] = object;
        g_entityMedia.sceneCount = count;
    }
}

void ClientEffects::ClientQueueSprite(unsigned* sprite) {
    int count = spriteCount;
    queuedSprites[count++] = sprite;
    spriteCount = count;
}

void ClientEntityMedia::ClientGameUpdateScene() {
    SHINE_GUARD("CClientGame::mfFrame") {
        if (g_cvar_cg_ShowInfo.integerValue)
            g_pEngineHost->PrintFormatted(5, "Snapshot: %d, Frame: %d, Time: %f, DeltaTime: %f\n",
                MEDIA_PARSER.messageSequence, g_nClient_frame_count, g_clientEffects.time, g_flClient_realtime);
        ClientUpdateViewWorldLeafAndAxes();
        ClientUpdateScheduledThunderSounds();
        ((ClientModels*)this)->ClientEmitScreenBloodEffect();
        ClientEffects* game = (ClientEffects*)this;
        if (!skipWorldObjects) {
            ClientPrepareSnapshotObjectsForFrame();
            ClientProcessVisibleSnapshotObjects();
            ClientRenderAndExpireMarks();
            ClientUpdateAndQueueSpriteEffects(game);
        }
        ClientQueueFirstPersonWeaponModel(&game->player);
        ClientUpdateAnimatedColorTable();
    } SHINE_UNGUARD
}

void ClientEntityMedia::RegisterClientVariableBatch_1000c8b0() {
    g_cvar_cg_NoMarks.ConsoleVariableRegister();
    g_cvar_cg_MarkTime.ConsoleVariableRegister();
    g_cvar_cg_Blood.ConsoleVariableRegister();
    g_cvar_cg_Gibs.ConsoleVariableRegister();
    g_cvar_cg_NoFootSteps.ConsoleVariableRegister();
    g_cvar_cg_ErrorDecay.ConsoleVariableRegister();
    g_cvar_cg_NoPredict.ConsoleVariableRegister();
    g_cvar_cg_NoPredictItems.ConsoleVariableRegister();
    g_cvar_cg_ShowEvents.ConsoleVariableRegister();
    g_cvar_cg_IconItems.ConsoleVariableRegister();
    g_cvar_cg_cartridgeCaseTime.ConsoleVariableRegister();
    g_cvar_cg_BrassTrail.ConsoleVariableRegister();
    g_cvar_cg_SmokeTrail.ConsoleVariableRegister();
    g_cvar_cg_NoSplash.ConsoleVariableRegister();
    g_cvar_cg_NoShadows.ConsoleVariableRegister();
    g_cvar_cg_ShowInfo.ConsoleVariableRegister();
    g_cvar_cg_NoSound.ConsoleVariableRegister();
    g_cvar_cg_NoStepSounds.ConsoleVariableRegister();
}

static inline void* ResizeArray(void* data, unsigned size) {
    return g_pMemoryAllocator->Reallocate(data, size, (unsigned)"TArray");
}

static inline void ReserveArray(ShineArray& array, int count, unsigned stride) {
    void* data = array.data;
    array.capacity = count;
    array.data = ResizeArray(data, count * stride);
}

void CClientGame::ClientStateInitialize() {
    SHINE_GUARD("CClientGame::mfInit") {
        ClientEntityMedia* game = (ClientEntityMedia*)this;
        game->RegisterClientVariableBatch_1000c8b0();
        ReserveArray(clientObjects, 1024, sizeof(EffectObject*));
        memset(clientObjects.data, 0, clientObjects.capacity * sizeof(EffectObject*));
        ReserveArray(visibleObjects, 1024, sizeof(EffectObject*));
        memset(visibleObjects.data, 0, visibleObjects.capacity * sizeof(EffectObject*));
        ReserveArray(dynamicLights, 32, 56);
        ReserveArray(trailNodes, 512, sizeof(MediaTrailNode));
        ReserveArray(lightStyles, 256, sizeof(CLightStyle));
        ReserveArray(sceneEntities, 1024, sizeof(EffectObject*));
        memset(sceneEntities.data, 0, sceneEntities.capacity * sizeof(EffectObject*));
        ReserveArray(renderSprites, 384, sizeof(unsigned*));
        memset(renderSprites.data, 0, renderSprites.capacity * sizeof(unsigned*));
        g_viewFrame.scene = game->scene;
        g_viewFrame.sprites = game->sprites;
        g_viewFrame.lights = dynamicLights.data;
        g_viewFrame.frame = -1;
        game->view = new PooledEffect;
        game->RegisterClientVariableBatch_10014590();
    } SHINE_UNGUARD
}

void ClientEntityMedia::ClientGameResetAndPrecache() {
    SHINE_GUARD("CClientGame::mfNewGame") {
        memset(trailNodes.data, 0, trailNodes.capacity * sizeof(MediaTrailNode));
        int i;
        for (i = 0; i < objectLimit; ++i)
            if (objects[i]) delete objects[i];
        memset(objects, 0, objectCapacity * sizeof(EffectObject*));
        g_entityMedia.ClientGetOrCreateObjectByNumber(0);
        for (i = 0; i < 1024; ++i)
            if (visible[i]) delete visible[i];
        memset(visible, 0, visibleCapacity * sizeof(EffectObject*));
        memset(lights.data, 0, lights.capacity * 56);
        memset(styles, 0, styleCapacity * sizeof(CLightStyle));
        if (scores) EngineFreeIfNonNull(scores);
        extraScores = 48;
        scores = (ClientScoreEntry*)operator new((maxClients + extraScores) * sizeof(ClientScoreEntry), "Scores");
        memset(scores, 0, (maxClients + extraScores) * sizeof(ClientScoreEntry));
        for (i = 0; i < g_nDeferred_scoreboard_queue_count; ++i) {
            scores[g_abScoreboard_received_flags[i]] = g_deferredScores[i];
            g_abScoreboard_received_flags[i] = 0;
        }
        g_nDeferred_scoreboard_queue_count = 0;
        ClientInitializeMarkObjectPool();
        ((ClientEffects*)this)->ClientInitializeSpriteObjectPool();
        freeTrails = (MediaTrailNode*)trailNodes.data;
        for (i = 0; i < 511; ++i) freeTrails[i].next = &freeTrails[i + 1];
        freeTrails[i].next = 0;
        colorTick = -1;
        ClientCopyGlobalVectorArrayRecords();
        ClientClearWeaponMediaCache();
        ClientClearWeaponMediaInitializedFlags();
        ClientPrecacheGameMedia();
        ((ClientEffects*)this)->ClientPrecacheWeaponMedia();
        g_playerMoveLocals.RegisterVariablesOnce_1011e730();
        processed = 0;
        latestSnapshot = 0;
        snap = 0;
        nextSnap = 0;
        validPrediction = 0;
        damageTime = 0;
        field2b4f8 = 0;
        landTime = 0;
        zoomed = 0;
        zoomTime = 0;
        fields42a14[1] = 0;
        g_viewFrame.flags = 0;
        field42a5c = 0;
        fields42a14[3] = 0;
        ((HudState*)&g_inputHud)->selection = -1;
        g_inputHud.ClientHudSetField08(0);
        memset(view, 0, sizeof(*view));
        memset(&g_predictionPlayer, 0, sizeof(g_predictionPlayer));
        memset(&g_weaponPredictionEntity, 0, sizeof(g_weaponPredictionEntity));
    } SHINE_UNGUARD
}

void ClientEntityMedia::ResetClientFrameStateAndNotifyRenderer() {
    sceneCount = 1;
    spriteCount = 0;
    lights.count = 0;
    ((FrameDisplay*)g_pIRender3D)->ResetFrame();
}

void* EffectObject::ClientTraceHitSurfaceMaterial(float* startPos, float* end, float* mins, float* maxs) {
    SHINE_GUARD("CCObject::mfTraceMaterial") {
        void* result = 0;
        ServerTraceResult tr;
        tr = ClientTraceWorldAndSnapshotObjects(startPos, mins, maxs, end, (int)this, 0x103u, 0);
        if (tr.fraction != 1) {
            SurfaceResource* resource = (SurfaceResource*)tr.surface->material;
            if (!resource) return 0;
            result = resource->material;
        }
        return result;
    } SHINE_UNGUARD
}

void CClientGame::ClientWriteGameMemoryDump(char* directory) {
    char path[1024], clock[256];
    if (!directory) return;
    g_dumpHost->CopyOrFormatString("CClientGame.dump", directory, path);
    g_pFileClientGameDump = fopen(path, "w");
    if (!g_pFileClientGameDump) return;
    _strtime(clock);
    fprintf(g_pFileClientGameDump, "time - %s; hosttime = %7.2f\n", clock, g_flServer_game_time);
    fprintf(g_pFileClientGameDump, "CClientGame size = %i\n", sizeof(CClientGame));
    int arrays = lightStyles.capacity * sizeof(CLightStyle) + trailNodes.capacity * 16 +
        dynamicLights.capacity * 56 + visibleObjects.capacity * sizeof(void*) +
        clientObjects.capacity * sizeof(void*) + renderSprites.capacity * sizeof(void*) +
        sceneEntities.capacity * sizeof(void*);
    fprintf(g_pFileClientGameDump, "Client Game Arrays size  = %i\n", arrays);
    int bytes = 0;
    ClientEntityMedia* game = (ClientEntityMedia*)this;
    if (clientObjects.count)
        for (int i = 0; i < game->objectLimit; ++i)
            if (game->objects[i]) bytes += sizeof(EffectObject);
    if (visibleObjects.count)
        for (int j = 0; j < 1024; ++j)
            if (game->visible[j]) bytes += sizeof(EffectObject);
    fprintf(g_pFileClientGameDump, "CCObject size            = %i\n", sizeof(EffectObject));
    fprintf(g_pFileClientGameDump, "Client Game Objects size = %i\n", bytes);
    fprintf(g_pFileClientGameDump, "total Client Game size   = %i\n", sizeof(CClientGame) + arrays + bytes);
    fprintf(g_pFileClientGameDump, "CClient size             = %i\n", sizeof(ClientRuntime));
    fflush(g_pFileClientGameDump);
    fclose(g_pFileClientGameDump);
}

void ClientWriteFormattedDebugLog(const char* fmt, ...) {
    // VC6 x86 cdecl stores the variadic arguments immediately after fmt.
    if (g_gameLog) vfprintf(g_gameLog, fmt, (char*)(&fmt + 1));
}

static inline void CopyPoint(float* out, const float* in) {
    out[0] = in[0];
    out[1] = in[1];
    out[2] = in[2];
}

struct MediaTrajectory {
    int kind;
    float start, duration, base[3], delta[3], gravity;
};

static inline void AdvancePoint(float* out, const float* start, float dt, const float* delta) {
    out[0] = start[0] + dt * delta[0];
    out[1] = start[1] + dt * delta[1];
    out[2] = start[2] + dt * delta[2];
}

void ClientEffects::ClientEvaluateTrajectory(int* state, float at, float* out) {
    MediaTrajectory* tr = (MediaTrajectory*)state;
    float dt;
    switch (tr->kind) {
    case 0: case 1: case 2:
        CopyPoint(out, tr->base);
        return;
    case 3:
        dt = at - tr->start;
        break;
    case 5:
        dt = (float)sin((at - tr->start) / tr->duration * 6.283185307179586f);
        break;
    case 4:
        if (at > tr->start + tr->duration) at = tr->start + tr->duration;
        dt = at - tr->start;
        if (dt < 0) dt = 0;
        break;
    case 6:
        dt = at - tr->start;
        AdvancePoint(out, tr->base, dt, tr->delta);
        out[2] -= 0.5 * tr->gravity * dt * dt;
        return;
    default:
        g_pEngineHost->ErrorFormatted("CClientGame::mfEvalTrajectory: unknown Trajectory Type: %i", tr->kind);
        return;
    }
    AdvancePoint(out, tr->base, dt, tr->delta);
}

void TrajectoryEvaluator::EvaluateDelta(int* state, float at, float* out) {
    MediaTrajectory* tr = (MediaTrajectory*)state;
    float dt;
    switch (tr->kind) {
    case 5:
        dt = (float)(cos((at - tr->start) / tr->duration * 6.283185307179586) * 0.5);
        out[0] = tr->delta[0] * dt;
        out[1] = tr->delta[1] * dt;
        out[2] = tr->delta[2] * dt;
        return;
    case 4:
        if (at > tr->start + tr->duration) {
            out[0] = out[1] = out[2] = 0;
            return;
        }
        // Fall through: a timed linear trajectory still has its original velocity.
    case 3:
        CopyPoint(out, tr->delta);
        return;
    case 0: case 1: case 2:
        out[0] = out[1] = out[2] = 0;
        return;
    case 6:
        dt = at - tr->start;
        CopyPoint(out, tr->delta);
        out[2] -= dt * tr->gravity;
        return;
    default:
        g_pEngineHost->ErrorFormatted("CClientGame::mfEvalTrajectoryDelta: unknown Trajectory Type: %i", tr->kind);
    }
}

void ClientEntityMedia::ClientReflectObjectTrajectoryOnCollision(EffectObject* obj, ServerTraceResult* trace) {
    float v[3];
    float impactTime = (float)(time - g_dEngine_frame_delta_sec + trace->fraction * g_dEngine_frame_delta_sec);
    ((TrajectoryEvaluator*)this)->EvaluateDelta(&obj->trajectory, impactTime, v);
    float* normal = trace->plane.normal;
    float dot = v[1]*normal[1];
    dot += v[0]*normal[0];
    dot += v[2]*normal[2];
    float scale = -2 * dot;
    AdvancePoint(obj->velocity, v, scale, normal);
    float bounce = obj->bounce;
    obj->velocity[0] *= bounce;
    obj->velocity[1] *= bounce;
    obj->velocity[2] *= bounce;
    CopyPoint(obj->base, trace->endPosition);
    obj->start = time;
    if (trace->allSolid || (normal[2] > 0 && (obj->velocity[2] < 40 ||
            obj->velocity[2] < -(obj->velocity[2] * g_dEngine_frame_delta_sec))))
        obj->trajectory = 1;
}

static inline void ScaleVector(float* out, const float* v, float scale) {
    out[0] = v[0] * scale;
    out[1] = v[1] * scale;
    out[2] = v[2] * scale;
}

void ClientEntityMedia::ClientAdjustObjectTrajectoryForCollision(EffectObject* obj, ServerTraceResult* trace) {
    if (trace->allSolid) {
        obj->kind = 1;
        return;
    }
    float velocity[3], direction[3];
    float impact = (float)(time - g_dEngine_frame_delta_sec + trace->fraction * g_dEngine_frame_delta_sec);
    ((TrajectoryEvaluator*)this)->EvaluateDelta(&obj->trajectory, impact, velocity);
    float speed = NormalizeDirection(velocity, direction);
    float* normal = trace->plane.normal;
    float along = velocity[0]*normal[0];
    along += velocity[2]*normal[2];
    along += velocity[1]*normal[1];
    float incidence = direction[0]*normal[0];
    incidence += direction[2]*normal[2];
    incidence += direction[1]*normal[1];
    if (incidence > -0.9 && incidence < -0.6) {
        obj->kind = 1;
        return;
    }
    obj->start = time;
    CopyPoint(obj->base, trace->endPosition);
    CopyPoint(obj->pose.origin, trace->endPosition);
    if (incidence < -0.9) {
        AdvancePoint(obj->velocity, velocity, -2 * along, normal);
        CopyPoint(obj->previous, trace->endPosition);
    } else {
        AdvancePoint(obj->velocity, velocity, -along, normal);
        float z = obj->velocity[2], y = obj->velocity[1], x = obj->velocity[0];
        float length = (float)sqrt(x*x+y*y+z*z);
        if (length) ScaleVector(obj->velocity, obj->velocity, 1 / length);
        ScaleVector(obj->velocity, obj->velocity, (float)(speed * 0.98));
        AdvancePoint(obj->velocity, obj->velocity, (float)(speed * 0.2), normal);
    }
}

void ClientEntityMedia::ClientResetSnapshotObjectInterpolation(EffectObject* obj) {
    obj->snapshotEvent = 32;
    obj->updatedAt = snap->serverTime;
    obj->previousTime = 0;
    obj->firedAt = 0;
    obj->pickupTime = 0;
    if (obj->effector) EffectEntityReleaseEffector(obj);
    obj->pose.origin[0] = obj->base[0];
    obj->pose.origin[1] = obj->base[1];
    obj->pose.origin[2] = obj->base[2];
    obj->renderAngles[0] = obj->angles[0];
    obj->renderAngles[1] = obj->angles[1];
    obj->renderAngles[2] = obj->angles[2];
    if (obj->kind == 2) ClientInitializeObjectAnimationState((CCObject*)obj, -2);
}

void ClientEntityMedia::ClientTransitionSnapshotObjectState(EffectObject* obj) {
    int changed = 0, switching = 0;
    CCObject* player = (CCObject*)obj;
    MediaSnapshotEntity* state = (MediaSnapshotEntity*)obj;
    if (obj->kind == 2) {
        if (state->spawnCount != state[1].spawnCount) ClientResetObjectAnimationAndEffects(player);
        if (obj->weapon != state[1].weapon) changed = 1;
        if (obj->switchWeapon != state[1].switchWeapon && state[1].switchWeapon >= 0) switching = 1;
    }
    if ((obj->flags ^ state[1].flags) & 0x40000) player->EffectEntityAssignEffectorFromMedia(76, 1, 1);
    obj->valid = 1;
    *state = state[1];
    if (changed) {
        obj->weaponId = obj->weapon;
        obj->pendingWeapon = -1;
        ClientSelectWeaponAnimationForMovement(player, 0, 1);
        ClientUpdateWeaponAttachmentState(player);
    }
    if (switching) {
        obj->weaponId = obj->weapon;
        obj->pendingWeapon = obj->switchWeapon;
        ClientStartWeaponSwitchAnimation(player);
        ClientSelectWeaponAnimationForMovement(player, 0, 1);
        ClientUpdateWeaponAttachmentState(player);
        if (obj->id == g_entityMedia.playerId) g_clientEffects.lastFire = 0;
    }
    if (!obj->interpolate) ClientResetSnapshotObjectInterpolation(obj);
    obj->interpolate = 0;
    ClientDispatchChangedSnapshotEvent(obj);
}

void ClientEntityMedia::ClientInstallInitialSnapshot(ActiveSnapshot* initial) {
    snap = initial;
    playerId = initial->player.clientEntityIndex;
    predicted = ClientGetOrCreateObjectByNumber(playerId);
    ClientQueueConsoleVariableSnapshot();
    g_playerMoveLocals.PlayerStateToClientEntityState(&initial->player, predicted, 0);
    predicted->model = initial->player.modelIndex;
    ((ClientModels*)this)->ClientBuildSnapshotCollisionObjectLists();
    NoOpCallback_10150920(initial->commands);
    ClientResetLocalPlayerSnapshotObject(this);
    for (int i = 0; i < snap->count; ++i) {
        MediaSnapshotEntity* state = &snap->entities[i];
        EffectObject* obj = ClientGetOrCreateObjectByNumber(state->number);
        *(MediaSnapshotEntity*)obj = *state;
        obj->interpolate = 0;
        obj->valid = 1;
        ClientResetSnapshotObjectInterpolation(obj);
        ClientDispatchChangedSnapshotEvent(obj);
    }
}

#define PACKET_ASSERT(test, text, line) \
    if (!(test)) g_pEngineHost->ErrorFormatted("Assert: Shine fatal error <%s>. Module: <%s>. Line: %d", \
        text, "F:\\prejects\\shine2\\ShineDll\\engine\\client\\ClientGame\\CGPackets.cpp", line)

void ClientEntityMedia::ClientTransitionToNextSnapshot() {
    PACKET_ASSERT(snap, "mSnap", 180);
    PACKET_ASSERT(nextSnap, "mNextSnap", 181);
    if (snap->player.persistent[5] != nextSnap->player.persistent[5])
        ClientResetObjectAnimationAndEffects((CCObject*)objects[snap->player.clientEntityIndex]);
    NoOpCallback_10150920(nextSnap->commands);
    int i;
    for (i = 0; i < snap->count; ++i)
        ClientGetOrCreateObjectByNumber(snap->entities[i].number)->valid = 0;
    ActiveSnapshot* old = snap;
    snap = nextSnap;
    playerId = snap->player.clientEntityIndex;
    predicted = objects[playerId];
    g_playerMoveLocals.PlayerStateToClientEntityState(&snap->player,
        ClientGetOrCreateObjectByNumber(snap->player.clientEntityIndex), 0);
    objects[snap->player.clientEntityIndex]->interpolate = 0;
    for (i = 0; i < snap->count; ++i)
        ClientTransitionSnapshotObjectState(ClientGetOrCreateObjectByNumber(snap->entities[i].number));
    nextSnap = 0;
    if (old) {
        CPlayerState *before = &old->player, *now = &snap->player;
        if ((now->renderFlags ^ before->renderFlags) & 0x40000) teleported = 1;
        if (g_demoPlaying || (snap->player.movementFlags & 0x1000) || g_cvar_cg_NoPredict.integerValue)
            ((ClientModels*)this)->ClientHandlePlayerStateTransition(now, before);
    }
}

EffectObject* ClientEntityMedia::ClientGetOrCreateObjectByNumber(int number) {
    if (number >= 1024)
        g_pEngineHost->ErrorFormatted("CClientGame::mfObjectNum: %i is an invalid number", number);
    EffectObject* obj = objects[number];
    if (!obj) {
        if (number >= objectLimit) objectLimit = number + 1;
        objects[number] = obj = new PooledEffect;
        obj->id = number;
        obj->pose.axis[0][0] = 1;
        obj->pose.axis[0][1] = 0;
        obj->pose.axis[0][2] = 0;
        obj->pose.axis[1][0] = 0;
        obj->pose.axis[1][1] = 1;
        obj->pose.axis[1][2] = 0;
        obj->pose.axis[2][0] = 0;
        obj->pose.axis[2][1] = 0;
        obj->pose.axis[2][2] = 1;
        obj->born = 0;
        obj->loopSound = 0;
    }
    return obj;
}

void ClientEntityMedia::ClientStageNextSnapshot(ActiveSnapshot* incoming) {
    nextSnap = incoming;
    EffectObject* obj = ClientGetOrCreateObjectByNumber(incoming->player.clientEntityIndex);
    g_playerMoveLocals.PlayerStateToClientEntityState(&incoming->player, (MediaSnapshotEntity*)obj + 1, 0);
    obj->interpolate = 1;
    for (int i = 0; i < incoming->count; ++i) {
        MediaSnapshotEntity* state = &incoming->entities[i];
        obj = ClientGetOrCreateObjectByNumber(state->number);
        ((MediaSnapshotEntity*)obj)[1] = *state;
        if (!obj->valid || ((state->flags ^ obj->flags) & 0x40000)) obj->interpolate = 0;
        else obj->interpolate = 1;
    }
    nextTeleported = 0;
    if (nextSnap->player.clientEntityIndex != snap->player.clientEntityIndex) nextTeleported = 1;
    if ((nextSnap->flags ^ snap->flags) & 4) nextTeleported = 1;
    ((ClientModels*)this)->ClientBuildSnapshotCollisionObjectLists();
}

ActiveSnapshot* ClientEntityMedia::ClientReadNextAvailableSnapshot() {
    if (processed > latestSnapshot + 1000)
        g_pEngineHost->PrintFormatted(3, "LatestSnapshotNum > ProcessedSnapshotNum (%i > %i)\n",
                                     processed, latestSnapshot);
    while (latestSnapshot < processed) {
        ActiveSnapshot* out = snap == snapshots ? snapshots + 1 : snapshots;
        if (MEDIA_PARSER.ClientGetSnapshotBySequence(++latestSnapshot, (ClientSnapshot*)out)) return out;
    }
    return 0;
}

void ClientEntityMedia::ClientAdvanceSnapshotsForTime() {
    int current = MEDIA_PARSER.lastPacket.messageNum;
    snapshotTime = MEDIA_PARSER.lastPacket.serverTime;
    if (current != processed) {
        if (current < processed)
            g_pEngineHost->PrintFormatted(3, "CurSnapshotNum < LatestSnapshotNum (%d < %d)\n", current, processed);
        processed = current;
    }
    while (!snap) {
        ActiveSnapshot* first = ClientReadNextAvailableSnapshot();
        if (!first) return;
        if (!(first->flags & 1)) ClientInstallInitialSnapshot(first);
    }
    for (;;) {
        if (!nextSnap) {
            ActiveSnapshot* incoming = ClientReadNextAvailableSnapshot();
            if (!incoming) break;
            ClientStageNextSnapshot(incoming);
            if (nextSnap->serverTime < snap->serverTime)
                g_pEngineHost->PrintFormatted(3, "Negative serverTime\n");
        }
        if (time >= snap->serverTime && time < nextSnap->serverTime) break;
        ClientTransitionToNextSnapshot();
    }
    PACKET_ASSERT(snap, "mSnap != NULL", 472);
    if (time < snap->serverTime) time = snap->serverTime;
    if (nextSnap) {
        PACKET_ASSERT(nextSnap->serverTime > time, "mNextSnap->serverTime > mTime", 481);
    }
}
#undef PACKET_ASSERT

#define BUILD_AXIS(angles, axis) do { \
    float right[3]; \
    AnglesToForwardRightUpVectors(angles, axis[0], right, axis[2]); \
    axis[1][0] = g_vectorOrigin[0] - right[0]; \
    axis[1][1] = g_vectorOrigin[1] - right[1]; \
    axis[1][2] = g_vectorOrigin[2] - right[2]; \
} while (0)

void ClientEntityMedia::ClientPrepareSnapshotObjectsForFrame() {
    SHINE_GUARD("CClientGame::mfAddPackObjects") {
        if (nextSnap) {
            float delta = nextSnap->serverTime - snap->serverTime;
            if (!delta) interpolation = 0;
            else interpolation = (time - snap->serverTime) / delta;
        } else interpolation = 0;
        int ms = (int)(time * 1000);
        autoAngles[0] = 0;
        autoAngles[1] = (ms & 2047) * (360.0f / 2048);
        autoAngles[2] = 0;
        fastAngles[0] = 0;
        fastAngles[1] = (ms & 1023) * (360.0f / 1024);
        fastAngles[2] = 0;
        BUILD_AXIS(autoAngles, autoAxis);
        {
            float right[3];
            float* left = fastAxis[1];
            AnglesToForwardRightUpVectors(fastAngles, fastAxis[0], right, fastAxis[2]);
            left[0] = g_vectorOrigin[0] - right[0];
            left[1] = g_vectorOrigin[1] - right[1];
            left[2] = g_vectorOrigin[2] - right[2];
        }
        CPlayerState* ps = &predictedState;
        g_playerMoveLocals.PlayerStateToClientEntityState(ps, predicted, 0);
        predicted->id = predictedState.clientEntityIndex;
        if (predictedState.weapon)
            g_sound.SoundDispatchLoadedEntryToBackend(predictedState.weapon, -1,
                predictedState.clientEntityIndex, 0xd1, predictedState.origin, 0, 0, 1, 0);
        predicted->model = predictedState.modelIndex;
        predicted->model2 = predictedState.modelIndex2;
        predicted->modelEffect = predictedState.effectCount;
        predicted->boneEffect = predictedState.boneEffectCount;
        memcpy(predicted->modelGroup, predictedState.modelGroupEffects, 8);
        predicted->ClientUpdateAndQueueSnapshotObject(0);
        for (int i = 0; i < snap->count; ++i)
            ClientGetOrCreateObjectByNumber(snap->entities[i].number)->ClientUpdateAndQueueSnapshotObject(0);
    } SHINE_UNGUARD
}

void EffectObject::ClientInterpolateSnapshotObjectTransform() {
    EffectObject* obj = this;
    if (!g_entityMedia.nextSnap)
        g_pEngineHost->ErrorFormatted("Assert: Shine fatal error <%s>. Module: <%s>. Line: %d",
            "gcCLG.mNextSnap != NULL", "F:\\prejects\\shine2\\ShineDll\\engine\\client\\ClientGame\\CGPackObjects.cpp", 101);
    float fraction = g_entityMedia.interpolation;
    float current[3], next[3];
    // Only the two trajectories from the staged state are evaluated.
    EffectObject* upcoming = (EffectObject*)obj->nextState;
    g_clientEffects.ClientEvaluateTrajectory(&obj->trajectory, g_entityMedia.snap->serverTime, current);
    g_clientEffects.ClientEvaluateTrajectory(&upcoming->trajectory, g_entityMedia.nextSnap->serverTime, next);
    for (int i = 0; i < 3; ++i)
        obj->pose.origin[i] = current[i] + fraction * (next[i] - current[i]);
    g_clientEffects.ClientEvaluateTrajectory(&obj->angleKind, g_entityMedia.snap->serverTime, current);
    g_clientEffects.ClientEvaluateTrajectory(&upcoming->angleKind, g_entityMedia.nextSnap->serverTime, next);
    obj->renderAngles[0] = InterpolateWrappedAngle(current[0], next[0], fraction);
    obj->renderAngles[1] = InterpolateWrappedAngle(current[1], next[1], fraction);
    obj->renderAngles[2] = InterpolateWrappedAngle(current[2], next[2], fraction);
}

static inline int AtOrigin(const float* v) {
    return fabs(v[0] - g_vectorOrigin[0]) <= 0.031 &&
           fabs(v[1] - g_vectorOrigin[1]) <= 0.031 &&
           fabs(v[2] - g_vectorOrigin[2]) <= 0.031;
}

void EffectObject::ClientEvaluateObjectRenderTransform() {
    EffectObject* obj = this;
    if (obj->interpolate && obj->trajectory == 2) {
        obj->ClientInterpolateSnapshotObjectTransform();
        return;
    }
    g_clientEffects.ClientEvaluateTrajectory(&obj->trajectory, g_clientEffects.time, obj->pose.origin);
    g_clientEffects.ClientEvaluateTrajectory(&obj->angleKind, g_clientEffects.time, obj->renderAngles);
    if (AtOrigin(obj->pose.origin) && AtOrigin(obj->renderAngles)) obj->flags350 |= 0x200;
    if (obj != g_entityMedia.predicted)
        g_ClientGame.ClientAdjustPositionForObjectMotion(obj->pose.origin, obj->groundObject,
            g_entityMedia.snap->serverTime, g_entityMedia.time, obj->pose.origin);
}

void EffectObject::ClientUpdateAndQueueSnapshotObject(int local) {
    flags350 &= ~0x200;
    if (!local) ClientEvaluateObjectRenderTransform();
    UpdateClientEntityEffectorAndSound(local);
    if (flags & 0x80000) return;
    EffectEntityUpdateEffector(local);
    switch (kind) {
    case 1: case 4: case 5: return;
    case 3:
        BUILD_AXIS(renderAngles, pose.axis);
        ClientQueueWeaponMediaObject(this);
        break;
    case 2:
        ClientUpdatePlayerObjectEffects((CCObject*)this);
        pose.axis[0][0] = 1;
        pose.axis[0][1] = 0;
        pose.axis[0][2] = 0;
        pose.axis[1][0] = 0;
        pose.axis[1][1] = 1;
        pose.axis[1][2] = 0;
        pose.axis[2][0] = 0;
        pose.axis[2][1] = 0;
        pose.axis[2][2] = 1;
        break;
    case 7: ClientUpdateWeaponProjectileObject(local); break;
    case 6: ClientUpdateBouncingModelObject(this); break;
    case 10: ClientUpdateBouncingRadialEffectObject(this); break;
    case 11: ClientUpdateMovingRadialEffectObject(this); break;
    default:
        BUILD_AXIS(renderAngles, pose.axis);
        ClientQueueObjectUpTo1024(this);
        break;
    }
    if (effects & 0x100) {
        float radius = (1 - (g_clientEffects.time - born) * decay) * 200;
        if (radius > 0) {
            unsigned char* bytes = (unsigned char*)&lightColor;
            float color[4];
            color[0] = bytes[0] * (1.0f / 255);
            color[1] = bytes[1] * (1.0f / 255);
            color[2] = bytes[2] * (1.0f / 255);
            color[3] = bytes[3] * (1.0f / 255);
            g_clientEffects.ClientAddDynamicLight(pose.origin, radius, color);
        }
    }
}

#undef BUILD_AXIS

void ClientQueueModifiedConsoleVariables() {
    char info[1024];
    unsigned console = g_eKey_dest == 1;
    if (console != g_cvar_cl_Console.integerValue) g_cvar_cl_Console.ConsoleVariableSetFloatValue((float)console);
    unsigned menu = g_eKey_dest == 3;
    if (menu != g_cvar_cl_Menu.integerValue) g_cvar_cl_Menu.ConsoleVariableSetFloatValue((float)menu);
    ConsoleVariableBuildModifiedInfoString(8, info);
    if (*info) {
        g_networkMessages.NetworkMessageWriteByte(&g_pClientConnection->channel.outgoing, 6);
        g_networkMessages.NetworkMessageWriteString(&g_pClientConnection->channel.outgoing, info);
        ConsoleVariableClearModifiedFlags(8);
    }
}

void ClientEntityMedia::ClientQueueConsoleVariableSnapshot() {
    char info[1024];
    ConsoleVariableBuildInfoString(0x408, info);
    if (*info) {
        g_networkMessages.NetworkMessageWriteByte(&g_pClientConnection->channel.queuedReliable, 6);
        g_networkMessages.NetworkMessageWriteString(&g_pClientConnection->channel.queuedReliable, info);
        ConsoleVariableClearModifiedFlags(0x408);
    }
}

extern "C" void __fastcall ClientEmitPlayerFlagTrailEffects(CCObject* obj) {
    unsigned flags = obj->powerups;
    if (!flags) return;
    float position[3], color[4];
    CopyPoint(position, obj->transform.origin);
    position[2] += 25;
    if (flags & 8) {
        obj->QueueClientFrameMediaObject(29);
        color[0] = 1;
        color[1] = 0.2f;
        color[2] = 0.2f;
        color[3] = 1;
        g_clientEffects.ClientAddDynamicLight(position, (float)(200 + (rand() & 31)), color);
    } else if (flags & 4) {
        obj->QueueClientFrameMediaObject(30);
        color[0] = 0.2f;
        color[1] = 0.2f;
        color[2] = 1;
        color[3] = 1;
        g_clientEffects.ClientAddDynamicLight(position, (float)(200 + (rand() & 31)), color);
    } else if (flags & 0x40) {
        color[0] = 0.4f;
        color[1] = 0.93f;
        color[2] = 0.91f;
        color[3] = 1;
        g_clientEffects.ClientAddDynamicLight(position, (float)(200 + (rand() & 31)), color);
    } else if (flags & 0x80) {
        color[0] = 0.95f;
        color[1] = 0.82f;
        color[2] = 0.35f;
        color[3] = 1;
        g_clientEffects.ClientAddDynamicLight(position, (float)(200 + (rand() & 31)), color);
    } else if (flags & 0x100) {
        color[0] = 0.3f;
        color[1] = 0.92f;
        color[2] = 0.45f;
        color[3] = 1;
        g_clientEffects.ClientAddDynamicLight(position, (float)(200 + (rand() & 31)), color);
    }
}
