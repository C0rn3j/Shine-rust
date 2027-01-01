#include "client_effects.h"

static inline void CopyVector(const float* in, float* out) {
    out[0] = in[0];
    out[1] = in[1];
    out[2] = in[2];
}

static inline void Advance(const float* base, float distance, const float* dir, float* out) {
    out[0] = base[0] + distance * dir[0];
    out[1] = base[1] + distance * dir[1];
    out[2] = base[2] + distance * dir[2];
}

static inline float UnitRandom() { return (float)((rand() & 32767) * (1.0f / 32767)); }
static inline float SignedRandom() { return (float)(2.0 * (UnitRandom() - 0.5)); }

static inline void White(float* color) {
    color[0] = 0.988235f;
    color[1] = 0.988235f;
    color[2] = 0.988235f;
    color[3] = 1;
}

static inline EffectRGBA PackColor(float* color) {
    EffectRGBA result;
    result.r = (unsigned char)(color[0] * 255);
    result.g = (unsigned char)(color[1] * 255);
    result.b = (unsigned char)(color[2] * 255);
    result.a = (unsigned char)(color[3] * 255);
    return result;
}

void __fastcall ClientUpdateAndQueueSpriteEffects(ClientEffects* game) {
    // The list head is embedded in the game. Save the link before freeing a sprite.
    EffectSprite* s = game->last;
    while (s != (EffectSprite*)&game->first) {
        EffectSprite* next = s->previous;
        int bake = 0;
        if (game->time >= s->expires || s->radius == 0) {
            if (s->kind == 2 && (s->flags & 0x2000))
                bake = 1;
            else {
                game->ClientFreeSpriteObject(s);
                s = next;
                continue;
            }
        }
        if (s->kind == 3) {
            game->ClientUpdateCurvedSpriteEffect(s);
            s = next;
            continue;
        }
        float fraction = (game->time - s->born) * s->inverseDuration;
        if (fraction < 0)
            fraction = 0;
        else if (fraction >= 1)
            fraction = 1;
        if (s->flags & 0x8000) {
            float barrel[3];
            (*g_modelTable)[game->view->model]->Attachment(game->view, "BarrelEnd", barrel);
            CopyVector(barrel, s->position);
        }
        int handle, alternate;
        if (s->count >= 1) {
            int frame = s->frameTime < 0 ? (int)(fraction * s->count) :
                (int)((game->time - s->born) / s->frameTime) % s->count;
            int last = s->count - 1;
            if (frame < 0)
                frame = 0;
            else if (frame >= last)
                frame = last;
            handle = s->handles[frame];
        } else {
            handle = s->handles[0];
        }
        if (s->altCount >= 1) {
            int frame = s->frameTime < 0 ? (int)(fraction * s->altCount) :
                (int)((game->time - s->born) / s->frameTime) % s->altCount;
            alternate = s->altHandles[frame];
        } else {
            alternate = s->altHandles[0];
        }
        if (s->flags & 0xf0)
            s->radius += (int)((s->flags >> 4) & 15);
        s->handle = (short)handle;
        s->angle = (s->flags & 1) ? s->baseAngle + fraction * 180 : s->baseAngle;
        if (s->flags & 0x400)
            s->position[2] = s->base[2] - fraction * s->velocity[2];
        if (s->flags & 0x800)
            game->ClientEvaluateTrajectory(&s->trajectory, game->time, s->position);
        fraction = 1 - fraction;
        EffectRGBA color = PackColor(s->color);
        if (s->flags & 0x100) {
            color.r *= fraction;
            color.g *= fraction;
            color.b *= fraction;
        }
        if (s->flags & 0x200)
            color.a *= fraction;
        s->packed = color;
        if (s->kind == 1) {
            color = PackColor(s->alternate);
            if (s->flags & 0x100) {
                color.r *= fraction;
                color.g *= fraction;
                color.b *= fraction;
            }
            if (s->flags & 0x200)
                color.a *= fraction;
            s->altPacked = color;
            s->altHandle = (short)alternate;
        }
        if (s->kind == 2) {
            float tint[4];
            CopyVector(s->color, tint);
            tint[3] = s->color[3];
            if (s->flags & 0x100) {
                tint[0] *= fraction;
                tint[1] *= fraction;
                tint[2] *= fraction;
            }
            if (s->flags & 0x200)
                tint[3] *= fraction;
            if (bake) {
                game->ClientProjectSurfaceMark(handle, s->position, s->base, s->angle, tint, 3, s->radius, 0);
                s->flags |= 0x1000;
            } else {
                game->ClientProjectSurfaceMark(handle, s->position, s->base, s->angle, tint, 0, s->radius, 1);
            }
        } else {
            game->ClientQueueSprite(&s->flags);
        }
        if (s->flags & 0x1000)
            game->ClientFreeSpriteObject(s);
        s = next;
    }
}

void RegisterClientVariableBatch_10014590() {
    g_cvar_v_writeavi.ConsoleVariableRegister();
    g_cvar_v_ThirdPerson.ConsoleVariableRegister();
    g_cvar_v_ThirdPersonAngle.ConsoleVariableRegister();
    g_cvar_v_ThirdPersonRange.ConsoleVariableRegister();
    g_cvar_v_DrawGun.ConsoleVariableRegister();
    g_cvar_v_fov.ConsoleVariableRegister();
    g_cvar_v_zoomfov.ConsoleVariableRegister();
    g_cvar_v_mViewKolbasa_aphases_accel.ConsoleVariableRegister();
    g_cvar_v_mViewKolbasa_avel_accel.ConsoleVariableRegister();
    g_cvar_v_mViewKolbasa_aconst_deccel.ConsoleVariableRegister();
    g_cvar_v_mViewKolbasa_a_deccel.ConsoleVariableRegister();
    g_cvar_v_RunPitch.ConsoleVariableRegister();
    g_cvar_v_RunRoll.ConsoleVariableRegister();
    g_cvar_v_BobPitch.ConsoleVariableRegister();
    g_cvar_v_BobRoll.ConsoleVariableRegister();
    g_cvar_v_BobUp.ConsoleVariableRegister();
    g_cvar_v_Gun_X.ConsoleVariableRegister();
    g_cvar_v_Gun_Y.ConsoleVariableRegister();
    g_cvar_v_Gun_Z.ConsoleVariableRegister();
}

void ClientEffects::ClientQueueWeaponModelAndEffect(EffectObject* gun, EffectPlayer*, EffectObject* owner) {
    ClientQueueObjectUpTo1024(gun);
    if (!(owner->weapon == 6 && (owner->flags & 0x8000)) && time - owner->firedAt > 0.02)
        return;
    WeaponMedia* media = &g_weaponMedia[owner->weapon];
    float* color = media->flash;
    if (media->flash[0] || color[1] || color[2] || color[3])
        ClientAddDynamicLight(gun->pose.origin, 200 + (rand() & 49), color);
}

void ClientEffects::ClientCalculateCenteredViewport() {
    int size;
    if (snapshot->player.moveType == 5) {
        size = 100;
    } else {
        size = g_cvar_viewsize.integerValue;
        if (size < 30) {
            g_cvar_viewsize.ConsoleVariableSetStringValue("30");
            size = 30;
        } else if (size > 100) {
            g_cvar_viewsize.ConsoleVariableSetStringValue("100");
            size = 100;
        }
    }
    int width = g_pIRender3D->width, height = g_pIRender3D->height;
    g_effectFrame.width = (width * size / 100) & ~1;
    g_effectFrame.height = (height * size / 100) & ~1;
    g_effectFrame.x = (width - g_effectFrame.width) / 2;
    g_effectFrame.y = (height - g_effectFrame.height) / 2;
}

void CopyClientModelStateBlocks(EffectAnimation* src, EffectAnimation* dst) {
    dst->model = src->model;
    for (int i = 0; i < 4; ++i) {
        if (src->layers[i].active > 0)
            dst->layers[i] = src->layers[i];
        else
            dst->layers[i].active = 0;
    }
    memcpy(dst->overrides, src->overrides, sizeof(dst->overrides));
}

void ClientPlayWeaponFireEffects(EffectObject* object) {
    if (!object)
        return;
    float origin[3], angles[3];
    int weapon;
    if (object->id == g_clientEffects.playerId) {
        object = g_clientEffects.predicted;
        weapon = g_clientEffects.player.stats[2];
        CopyVector(g_clientEffects.player.origin, origin);
        CopyVector(g_clientEffects.player.angles, angles);
    } else {
        weapon = object->weapon;
        CopyVector(object->base, origin);
        CopyVector(object->angles, angles);
    }
    if (weapon < 0 || weapon > 7)
        return;
    ClientWeaponFireAnimation(object);
    object->firedAt = g_clientEffects.time;
    WeaponMedia* media = &g_weaponMedia[weapon];
    int i;
    for (i = 0; i < 4 && media->sounds[i]; ++i) {}
    if (i > 0) {
        i = rand() % i;
        if (media->sounds[i]) {
            float forward[3], up[3];
            AnglesToForwardRightUpVectors(angles, forward, 0, up);
            Advance(origin, 5, forward, origin);
            Advance(origin, 10, up, origin);
            g_sound.SoundDispatchLoadedEntryToBackend(media->sounds[i], -1, object->id, 1, origin, 0, 0, 0, 0);
        }
    }
    if (media->eject && g_cvar_cg_cartridgeCaseTime.numericValue > 0)
        media->eject(object);
}

PredictionEntity* BuildTempClientPlayerModelState(EffectObject* object) {
    g_predictionEntity.player = &g_predictionPlayer;
    g_predictionEntity.model = g_clientEffects.view->model;
    CopyVector(object->pose.origin, g_predictionEntity.origin);
    g_predictionEntity.health = g_clientEffects.player.stats[0];
    g_predictionPlayer.buttons = 0;
    if ((!g_demoPlaying && (g_attackButtons & 3)) ||
        (g_demoPlaying && g_clientEffects.lastFire == g_clientEffects.time)) {
        g_predictionPlayer.buttons = 1;
    }
    int weapon = g_predictionPlayer.stats[2];
    int previous = g_predictionPlayer.stats[1];
    memcpy(g_predictionPlayer.stats, g_clientEffects.player.stats, sizeof(g_predictionPlayer.stats));
    memcpy(g_predictionPlayer.ammo, g_clientEffects.player.ammo, sizeof(g_predictionPlayer.ammo));
    g_predictionPlayer.stats[2] = (short)weapon;
    g_predictionPlayer.stats[1] = (short)previous;
    return &g_predictionEntity;
}

void ClientEffects::ClientUpdateLocalPlayerWeaponModel(EffectObject* object) {
    if (player.stats[2] >= 0 && player.stats[2] <= 16)
        view->model = (unsigned char)g_effectItems[g_predictionPlayer.stats[2]].viewModelIndex;
    else
        view->model = 0;
    if (g_clientEffects.player.stats[0] > 0) {
        PredictionEntity* entity = BuildTempClientPlayerModelState(object);
        float saved = g_serverSimTime;
        g_serverSimTime = g_clientEffects.time;
        g_weaponOwner = object;
        DispatchPlayerWeaponAction(entity);
        g_weaponOwner = 0;
        g_serverSimTime = saved;
        CopyClientModelStateBlocks(&g_predictionPlayer.animation, &view->animation);
    }
}

int ClientEffects::ResolveClientMediaModelResource(const char* name) {
    if (name && *name) {
        EffectModel* model = g_pIRender3D->LoadModel(name, 1);
        if (model)
            return model->handle;
    }
    return 0;
}

int ClientEffects::ResolveRendererAssetHandle(const char* name) {
    if (name && *name) {
        EffectResource* resource = g_pIRender3D->LoadEffector(name, -1, 3, 0);
        if (resource && !(resource->flags & 0x10000))
            return resource->handle;
    }
    return 0;
}

int ClientEffects::ClientLoadSoundIfNamed(const char* name) {
    return name && *name ? SoundRegisterAndLoadByName(name, 0) : 0;
}

static inline void SetLight(float* color, float r, float g, float b) {
    color[0] = r;
    color[1] = g;
    color[2] = b;
    color[3] = 1;
}

void ClientEffects::ClientInitializeWeaponMediaEntry(int id) {
    WeaponMedia* media = &g_weaponMedia[id];
    if (media->initialized)
        return;
    memset(media, 0, sizeof(*media));
    media->initialized = 1;
    EffectItem* item = &g_effectItems[id];
    media->item = item;
    ClientResolveWeaponMedia(item);
    media->model = ResolveClientMediaModelResource(item->model);
    EffectModel* model = (*g_modelTable)[media->model];
    float mins[3], maxs[3];
    CopyVector(model->mins, mins);
    CopyVector(model->maxs, maxs);
    for (int i = 0; i < 3; ++i)
        media->center[i] = mins[i] + (maxs[i] - mins[i]) * 0.5f;
    media->icon = ResolveRendererAssetHandle(item->icon);
    if (item->ammo) {
        EffectItem* ammo = FindItemDefinitionByClassName(item->ammo);
        if (ammo && ammo->model) {
            ClientResolveWeaponMedia(ammo);
            media->ammoModel = ResolveClientMediaModelResource(ammo->model);
            media->ammoIcon = ResolveRendererAssetHandle(ammo->icon);
        }
    }
    media->viewModel = ResolveClientMediaModelResource(item->viewModel);
    switch (id) {
    case 0:
        media->sounds[0] = ClientLoadSoundIfNamed("weapon/pistol/shot_2.wav");
        White(media->flash);
        media->eject = ClientEjectBulletShellCasing;
        break;
    case 1:
        media->sounds[0] = ClientLoadSoundIfNamed("weapon/mg/mg_1.wav");
        media->sounds[1] = ClientLoadSoundIfNamed("weapon/mg/mg_2.wav");
        White(media->flash);
        media->eject = ClientEjectBulletShellCasing;
        break;
    case 2:
        media->sounds[0] = ClientLoadSoundIfNamed("weapon/shotgun/shot_1.wav");
        White(media->flash);
        media->eject = ClientEjectShotgunShellCasing;
        break;
    case 3:
        media->projectile = ResolveClientMediaModelResource("level/grenade.smd");
        media->trail = ClientSpawnProjectileSmokeTrail;
        media->lightRadius = 300;
        media->trailTime = 1.5f;
        media->trailRadius = 50;
        SetLight(media->light, 1, 0.498039f, 0);
        SetLight(media->flash, 1, 0.498039f, 0);
        media->sounds[0] = ClientLoadSoundIfNamed("weapon/gl/shot.wav");
        break;
    case 4:
        media->sounds[0] = ClientLoadSoundIfNamed("weapon/rifle/shot.wav");
        White(media->flash);
        media->eject = ClientEjectBulletShellCasing;
        break;
    case 5:
        media->projectile = ResolveClientMediaModelResource("level/rocket.smd");
        media->flySound = ClientLoadSoundIfNamed("weapon/rl/fly.wav");
        media->trail = ClientSpawnProjectileSmokeTrail;
        media->lightRadius = 200;
        media->trailTime = 2;
        media->trailRadius = 64;
        SetLight(media->light, 1, 0.75f, 0);
        SetLight(media->flash, 1, 0.75f, 0);
        media->sounds[0] = ClientLoadSoundIfNamed("weapon/rl/rl_6_1.wav");
        media->sounds[1] = ClientLoadSoundIfNamed("weapon/rl/rl_4_1.wav");
        media->sounds[2] = ClientLoadSoundIfNamed("weapon/rl/rl_1_1.wav");
        break;
    case 6:
        media->projectile = 0;
        SetLight(media->flash, 1, 0.75f, 0);
        media->sounds[0] = ClientLoadSoundIfNamed("weapon/hyperblaster/shot.wav");
        break;
    case 7:
        media->projectile = 0;
        SetLight(media->flash, 1, 0.75f, 0);
        break;
    case 8:
        media->projectile = 0;
        SetLight(media->flash, 1, 0.75f, 0);
        SetLight(media->light, 0, 0.4f, 1);
        media->lightRadius = 500;
        media->flySound = ClientLoadSoundIfNamed("weapon/supersonic/fly1.wav");
        break;
    }
}

void ClientClearWeaponMediaInitializedFlags() {
    for (int i = 0; i < 16; ++i)
        g_weaponMedia[i].initialized = 0;
}

struct WeaponLabel { int fields00[3]; const char* text; };
static inline const char* WeaponText(NameHandle name) {
    WeaponLabel* entry;
    if (name.index < Localization::overrides.count &&
        (entry = ((WeaponLabel**)Localization::overrides.data)[name.index]) != 0)
        return entry->text;
    return name.Text();
}

void ClientEffects::ClientPrecacheWeaponMedia() {
    g_appScreen.ClientSetAndDrawLoadingText(WeaponText(NameHandle("PrecacheWeapons", 0)),
                                             13, 1, -1, g_loadingProgress);
    ClientInitializeWeaponMediaEntry(0);
    ClientInitializeWeaponMediaEntry(1);
    ClientInitializeWeaponMediaEntry(2);
    ClientInitializeWeaponMediaEntry(3);
    ClientInitializeWeaponMediaEntry(4);
    ClientInitializeWeaponMediaEntry(5);
    ClientInitializeWeaponMediaEntry(6);
    ClientInitializeWeaponMediaEntry(7);
    ClientInitializeWeaponMediaEntry(8);
}

void EffectObject::ClientUpdateWeaponProjectileObject(int) {
    // Preserve the shipped strict comparison, including the boundary value 16.
    if (weapon > 16)
        weapon = 0;
    WeaponMedia* media = &g_weaponMedia[weapon];
    if (media->trail)
        media->trail(this, media);
    float radius = media->lightRadius;
    if (radius)
        g_clientEffects.ClientAddDynamicLight(pose.origin, radius, media->light);
    if (media->flySound) {
        float speed[3];
        g_trajectoryEvaluator.EvaluateDelta(&trajectory, g_clientEffects.time, speed);
        g_effectAudio.SoundDispatchLoadedEntryToBackend(media->flySound, -1, id, 0x93, pose.origin, speed, 0, 1, 0);
    }
    if (weapon == 6) {
        float color[4];
        White(color);
        g_clientEffects.ClientCreateSpriteEffect(pose.origin, 43, 0x1010, 0.075f, -1, 3, color);
        ClientDrawProjectileRadialEffect();
    } else {
        model = (unsigned char)media->projectile;
    }
    if (trajectory != 1)
        BuildPerpendicularAxisWithRoll(pose.axis, g_clientEffects.time * 250);
    else
        BuildPerpendicularAxisWithRoll(pose.axis, roll);
    if (media->projectile || effector)
        ClientQueueObjectUpTo1024(this);
}

#define CHECK_MEDIA(condition, expression, line) \
    if (!(condition)) g_pEngineHost->ErrorFormatted("Assert: Shine fatal error <%s>. Module: <%s>. Line: %d", \
        expression, "F:\\prejects\\shine2\\ShineDll\\engine\\client\\ClientGame\\CGWeaponEfs.cpp", line)

static inline void CasingAxis(float* angles, float axis[3][3]) {
    float right[3];
    AnglesToForwardRightUpVectors(angles, axis[0], right, axis[2]);
    axis[1][0] = g_vectorOrigin[0] - right[0];
    axis[1][1] = g_vectorOrigin[1] - right[1];
    axis[1][2] = g_vectorOrigin[2] - right[2];
}

static inline void RotateCasingVector(float* v, float axis[3][3], float* result) {
    result[0] = axis[0][0] * v[0] + (float)(axis[1][0] * v[1] + axis[2][0] * v[2]);
    result[1] = axis[0][1] * v[0] + (float)(axis[1][1] * v[1] + axis[2][1] * v[2]);
    result[2] = axis[0][2] * v[0] + (float)(axis[1][2] * v[1] + axis[2][2] * v[2]);
}

static inline float ShotgunCasingLifetime(float duration, float variation) {
    return duration * 3 + variation * UnitRandom();
}

static inline float BulletCasingExpiry(EffectObject* obj, float variation, float duration) {
    return obj->born + (float)(variation * 0.25f) * UnitRandom() + duration;
}

void ClientEjectShotgunShellCasing(EffectObject* owner) {
    if (g_cvar_cg_cartridgeCaseTime.numericValue <= 0)
        return;
    for (int i = 0; i < 1; ++i) {
        float waterScale = 1;
        float velocity[3], axis[3][3], offset[3], position[3], rotated[3];
        EffectObject* obj = g_clientEffects.ClientAllocateOrReuseObject();
        velocity[0] = (SignedRandom() + 1.0) * 60.0;
        if (i == 0)
            velocity[1] = SignedRandom() * 10.0 + 40.0;
        else
            velocity[1] = SignedRandom() * 10.0 - 40.0;
        velocity[2] = SignedRandom() * 50.0 + 100.0;
        obj->kind = 6;
        obj->born = g_clientEffects.time;
        obj->expires = obj->born + ShotgunCasingLifetime(g_cvar_cg_cartridgeCaseTime.numericValue,
                                                          g_cvar_cg_cartridgeCaseTime.numericValue);
        obj->modelGroup[0] = 1;
        obj->trajectory = 6;
        obj->start = g_clientEffects.time;
        obj->gravity = (float)(g_cvar_sv_gravity.numericValue * 1.0f);
        float right[3];
        AnglesToForwardRightUpVectors(owner->renderAngles, axis[0], right, axis[2]);
        axis[1][0] = g_vectorOrigin[0] - right[0];
        axis[1][1] = g_vectorOrigin[1] - right[1];
        axis[1][2] = g_vectorOrigin[2] - right[2];
        offset[0] = 8;
        offset[1] = 0;
        offset[2] = 42;
        position[0] = axis[0][0] * offset[0] + axis[2][0] * offset[2];
        position[1] = axis[0][1] * offset[0] + axis[2][1] * offset[2];
        position[2] = axis[0][2] * offset[0] + axis[2][2] * offset[2];
        obj->pose.origin[0] = owner->pose.origin[0] + position[0];
        obj->pose.origin[1] = owner->pose.origin[1] + position[1];
        obj->pose.origin[2] = owner->pose.origin[2] + position[2];
        obj->base[0] = obj->pose.origin[0];
        obj->base[1] = obj->pose.origin[1];
        obj->base[2] = obj->pose.origin[2];
        if (ClientPointContents(obj->pose.origin) & 32)
            waterScale = 0.1f;
        RotateCasingVector(velocity, axis, rotated);
        obj->velocity[0] = rotated[0] * waterScale;
        obj->velocity[1] = rotated[1] * waterScale;
        obj->velocity[2] = rotated[2] * waterScale;
        CopyVector(g_effectIdentity[0], obj->pose.axis[0]);
        CopyVector(g_effectIdentity[1], obj->pose.axis[1]);
        CopyVector(g_effectIdentity[2], obj->pose.axis[2]);
        EffectMedia* media = g_clientEffects.ClientLookupMedia(66, -1, 0, 1);
        CHECK_MEDIA(media, "Media", 123);
        CHECK_MEDIA(media->type == 3, "Media->MediaType == eMT_Model", 124);
        obj->model = (unsigned char)media->handle;
        obj->bounce = 0.6f;
        obj->angleKind = 3;
        obj->angleStart = g_clientEffects.time;
        obj->angles[0] = rand() & 31;
        obj->angles[1] = rand() & 31;
        obj->angles[2] = rand() & 31;
        obj->spin[0] = 30;
        obj->spin[1] = 5;
        obj->spin[2] = 0;
        obj->storedEffector = 0;
        obj->effects = 0x8000;
        obj->sound = 67;
        obj->mark = -1;
    }
}

void ClientEjectBulletShellCasing(EffectObject* owner) {
    float waterScale = 1;
    if (g_cvar_cg_cartridgeCaseTime.numericValue <= 0)
        return;
    float velocity[3], axis[3][3], offset[3], position[3], rotated[3];
    EffectObject* obj = g_clientEffects.ClientAllocateOrReuseObject();
    velocity[0] = 0;
    velocity[1] = SignedRandom() * 40.0 - 50.0;
    velocity[2] = SignedRandom() * 50.0 + 100.0;
    obj->kind = 6;
    obj->born = g_clientEffects.time;
    obj->expires = BulletCasingExpiry(obj, g_cvar_cg_cartridgeCaseTime.numericValue,
                                      g_cvar_cg_cartridgeCaseTime.numericValue);
    obj->modelGroup[0] = 0;
    obj->trajectory = 6;
    obj->start = (-(rand() & 15) - (int)(g_clientEffects.time * -1000)) * 0.001;
    obj->gravity = (float)(g_cvar_sv_gravity.numericValue * 1.0f);
    CasingAxis(owner->renderAngles, axis);
    offset[0] = 8;
    offset[1] = -4;
    offset[2] = 42;
    RotateCasingVector(offset, axis, position);
    obj->pose.origin[0] = owner->pose.origin[0] + position[0];
    obj->pose.origin[1] = owner->pose.origin[1] + position[1];
    obj->pose.origin[2] = owner->pose.origin[2] + position[2];
    obj->base[0] = obj->pose.origin[0];
    obj->base[1] = obj->pose.origin[1];
    obj->base[2] = obj->pose.origin[2];
    if (ClientPointContents(obj->pose.origin) & 32)
        waterScale = 0.1f;
    RotateCasingVector(velocity, axis, rotated);
    obj->velocity[0] = rotated[0] * waterScale;
    obj->velocity[1] = rotated[1] * waterScale;
    obj->velocity[2] = rotated[2] * waterScale;
    CopyVector(g_effectIdentity[0], obj->pose.axis[0]);
    CopyVector(g_effectIdentity[1], obj->pose.axis[1]);
    CopyVector(g_effectIdentity[2], obj->pose.axis[2]);
    EffectMedia* media = g_clientEffects.ClientLookupMedia(66, -1, 0, 1);
    CHECK_MEDIA(media, "Media", 201);
    CHECK_MEDIA(media->type == 3, "Media->MediaType == eMT_Model", 202);
    obj->model = (unsigned char)media->handle;
    obj->storedEffector = 0;
    obj->bounce = 0.4 * waterScale;
    obj->angleKind = 3;
    obj->angleStart = g_clientEffects.time;
    obj->angles[0] = rand() & 31;
    obj->angles[1] = rand() & 31;
    obj->angles[2] = rand() & 31;
    obj->spin[0] = SignedRandom() * 180.0 + 40.0;
    obj->spin[1] = SignedRandom() * 180.0 + 20.0;
    obj->spin[2] = SignedRandom() * 180.0 + 150.0;
    obj->effects = 0x8000;
    obj->sound = 67;
    obj->mark = -1;
}

void ClientEffects::ClientProjectObjectCollisionMark(EffectObject* obj, EffectTrace* trace) {
    if (obj->mark >= 0) {
        int size = obj->markSize + (rand() & 31);
        EffectMedia* media = ClientLookupMedia(obj->mark, -1, 0, 1);
        CHECK_MEDIA(media, "Media", 439);
        CHECK_MEDIA(media->type == 1, "Media->MediaType == eMT_Effector", 440);
        float color[4];
        White(color);
        ClientProjectSurfaceMark(media->handle, trace->end, trace->normal,
                                 UnitRandom() * 360, color, 18, (float)size, 0);
        obj->mark = -1;
    }
}

void ClientEffects::ClientPlayObjectCollisionSound(EffectObject* obj, EffectTrace* trace) {
    if (obj->sound >= 0) {
        EffectMedia* media = ClientLookupMedia(obj->sound, -1, 0, 1);
        CHECK_MEDIA(media, "Media", 459);
        CHECK_MEDIA(media->type == 2, "Media->MediaType == eMT_Sound", 460);
        g_sound.SoundDispatchLoadedEntryToBackend(media->handle, -1, -1, 1, trace->end, 0, 0, 0, 0);
        obj->sound = -1;
    }
}

void ClientEffects::ClientSpawnType6ModelFragment(float* pos, float* vel, int model) {
    EffectObject* obj = ClientAllocateOrReuseObject();
    CHECK_MEDIA(obj, "obj", 539);
    EffectMedia* media = ClientLookupMedia(model, -1, 0, 1);
    CHECK_MEDIA(media, "Media", 542);
    CHECK_MEDIA(media->type == 3, "Media->MediaType == eMT_Model", 543);
    obj->model = (unsigned char)media->handle;
    obj->kind = 6;
    obj->born = time;
    obj->expires = obj->born + UnitRandom() * 3 + 5;
    CopyVector(pos, obj->pose.origin);
    obj->pose.axis[0][0] = 1;
    obj->pose.axis[0][1] = 0;
    obj->pose.axis[0][2] = 0;
    obj->pose.axis[1][0] = 0;
    obj->pose.axis[1][1] = 1;
    obj->pose.axis[1][2] = 0;
    obj->pose.axis[2][0] = 0;
    obj->pose.axis[2][1] = 0;
    obj->pose.axis[2][2] = 1;
    obj->trajectory = 6;
    obj->storedEffector = 0;
    CopyVector(pos, obj->base);
    CopyVector(vel, obj->velocity);
    obj->start = time;
    obj->gravity = (float)(g_cvar_sv_gravity.numericValue * 1.0f);
    obj->bounce = 0.3f;
    obj->angleKind = 3;
    obj->angleStart = g_clientEffects.time;
    obj->angles[0] = rand() & 31;
    obj->angles[1] = rand() & 31;
    obj->angles[2] = rand() & 31;
    obj->spin[0] = SignedRandom();
    obj->spin[1] = SignedRandom();
    obj->spin[2] = 0;
    obj->effects = 0x8000;
    obj->sound = -1;
    obj->mark = 21;
    obj->markSize = 16;
}

void ClientEffects::ClientSpawnRandomizedModelFragments(float* origin, int count, float* normal) {
    for (int i = 0; i < count; ++i) {
        float position[3], velocity[3];
        Advance(origin, 3.0 + 2.0 * SignedRandom(), normal, position);
        velocity[0] = SignedRandom() * 400.0;
        velocity[1] = SignedRandom() * 400.0;
        velocity[2] = SignedRandom() * 400.0 + 300.0;
        ClientSpawnType6ModelFragment(position, velocity, 32);
    }
}

static inline float NormalizeEffectVector(float* v) {
    float length = (float)sqrt(v[0]*v[0] + v[1]*v[1] + v[2]*v[2]);
    if (length == 0)
        return 0;
    float inverse = 1.0f / length;
    v[0] *= inverse;
    v[1] *= inverse;
    v[2] *= inverse;
    return length;
}

void ClientEffects::ClientSpawnSpriteTrailAlongSegment(float* start, float* end, float spacing) {
    float position[3], step[3];
    position[0] = start[0];
    position[1] = start[1];
    position[2] = start[2];
    step[0] = end[0] - start[0];
    step[1] = end[1] - start[1];
    step[2] = end[2] - start[2];
    float length = NormalizeEffectVector(step);
    int i = rand() % (int)spacing;
    Advance(position, (float)i, step, position);
    step[0] *= spacing;
    step[1] *= spacing;
    step[2] *= spacing;
    for (; i < length; i += spacing) {
        float color[4];
        White(color);
        EffectSprite* sprite = ClientCreateSpriteEffect(position, 39, 0xa00,
            (UnitRandom() + 0.2) * 1.2, -1, 3, color);
        sprite->trajectory = 3;
        sprite->start = time;
        CopyVector(position, sprite->base);
        sprite->velocity[0] = SignedRandom() * 5.0;
        sprite->velocity[1] = SignedRandom() * 5.0;
        sprite->velocity[2] = SignedRandom() * 5.0 + 6.0;
        position[0] = step[0] + position[0];
        position[1] = step[1] + position[1];
        position[2] = step[2] + position[2];
    }
}

void ClientEffects::ClientSpawnEffectsAndContentsTrail(float* muzzle, float* impact, float* normal) {
    float pos[3];
    Advance(impact, 0.2f, normal, pos);
    ClientSpawnEffectObject(2, 0, pos, normal, -1, 0, 0, 0);
    ClientSpawnEffectObject(3, muzzle, pos, normal, -1, 16, 1, 0);
    int from = ClientPointContents(muzzle);
    int to = ClientPointContents(pos);
    EffectTrace trace;
    if (from == to) {
        if (from & 32) {
            ClientSpawnSpriteTrailAlongSegment(muzzle, pos, 32);
            return;
        }
    } else if (from & 32) {
        trace = ClientTraceWorldAndSnapshotObjects(pos, 0, 0, muzzle, 0, 32, 0);
        ClientSpawnSpriteTrailAlongSegment(muzzle, trace.end, 32);
        return;
    }
    if (to & 32) {
        trace = ClientTraceWorldAndSnapshotObjects(muzzle, 0, 0, pos, 0, 32, 0);
        ClientSpawnSpriteTrailAlongSegment(pos, trace.end, 32);
    }
}

void ClientEffects::ClientSpawnSpriteEffectAndSound(float* origin, float* normal) {
    float color[4];
    White(color);
    EffectSprite* sprite = ClientCreateSpriteEffect(origin, 40, 0x272, 0.25f, -1, 1 + UnitRandom() * 4, color);
    sprite->kind = 2;
    CopyVector(normal, sprite->base);
    ClientSpawnEffectObject(41, 0, origin, normal, -1, 0x10000, 1, 0);
    ClientPlaySound(-1, 0, 68, 0);
}

void ClientEffects::ClientSpawnRandomCurvedSpriteAndMark(float* start, float* end, float* normal) {
    float right[3], up[3], direction[3], first[3], second[3], vel1[3], vel2[3];
    EffectTint colors[2];
    BuildPerpendicularVectorPair(normal, right, up);
    direction[0] = end[0] - start[0];
    direction[1] = end[1] - start[1];
    direction[2] = end[2] - start[2];
    float length = NormalizeEffectVector(direction);
    Advance(start, length * 0.5f, direction, first);
    Advance(start, length * 0.25f, direction, second);
    VectorToPitchYawAngles(direction, vel1);
    vel1[2] += SignedRandom() * 360.0;
    AnglesToForwardRightUpVectors(vel1, 0, 0, vel1);
    VectorToPitchYawAngles(direction, vel2);
    vel2[2] += SignedRandom() * 360.0;
    AnglesToForwardRightUpVectors(vel2, 0, 0, vel2);
    vel1[0] *= 12 + rand() * (140.0f / 32767);
    vel1[1] *= 12 + rand() * (140.0f / 32767);
    vel1[2] *= 12 + rand() * (140.0f / 32767);
    vel2[0] *= 12 - rand() * (140.0f / 32767);
    vel2[1] *= 12 - rand() * (140.0f / 32767);
    vel2[2] *= 12 - rand() * (140.0f / 32767);
    White(colors[1].value);
    SetLight(colors[0].value, 0, 0, 1);
    ClientCreateCurvedSpriteEffect(start, end, first, second, vel1, vel2, 0, 0,
                                   1.5f, 1.5f, 1, 1, 0.15f, colors[1], colors[0], 100, 8);
    if (g_nEngine_frame_counter % 3) {
        colors[1].value[0] = colors[1].value[1] = colors[1].value[2] = colors[1].value[3] = 1;
        float angle = (rand() & 32767) * (360.0f / 32767);
        // VC6 reuses the angle slot for the uninitialized mark flags. The DLL
        // reads that slot at 10018293 and ORs the float's bit pattern with 18.
        int flags;
        EffectMedia* media = ClientLookupMedia(20, -1, 1, 1);
        ClientProjectSurfaceMark(media->handle, end, normal, angle, colors[1].value,
                                 flags | 18, 16, 0);
    }
}

// Inferred storage extent: the radial UV table follows at +0x27c in five
// builds. Only the first 50 vectors are initialized and used by the burst.
float g_shockDirections[53][3] = {
    {0,0,1}, {0,0,-1}, {0,1,0}, {0,-1,0}, {1,0,0}, {-1,0,0},
    {1,1,1}, {-1,-1,-1}, {-1,1,1}, {1,-1,1}, {1,1,-1}, {-1,-1,1}, {-1,1,-1}, {1,-1,-1},
    {1,1,0}, {1,0,1}, {0,1,1}, {-1,1,0}, {1,-1,0}, {-1,0,1},
    {1,0,-1}, {0,-1,1}, {0,1,-1}, {-1,-1,0}, {-1,0,-1}, {0,-1,-1},
    {-1,-.5f,-.5f}, {-1,-.5f,.5f}, {-1,.5f,-.5f}, {-1,.5f,.5f},
    {1,-.5f,-.5f}, {1,-.5f,.5f}, {1,.5f,-.5f}, {1,.5f,.5f},
    {-.5f,-1,-.5f}, {.5f,-1,-.5f}, {-.5f,-1,.5f}, {.5f,-1,.5f},
    {-.5f,1,-.5f}, {.5f,1,-.5f}, {-.5f,1,.5f}, {.5f,1,.5f},
    {-.5f,-.5f,-1}, {.5f,-.5f,-1}, {-.5f,.5f,-1}, {.5f,.5f,-1},
    {-.5f,-.5f,1}, {.5f,-.5f,1}, {-.5f,.5f,1}, {.5f,.5f,1}
};

static inline float NormalizeDirection(float* in, float* out) {
    float length = (float)sqrt(in[0]*in[0] + in[1]*in[1] + in[2]*in[2]);
    if (length == 0) {
        out[0] = out[1] = out[2] = 0;
        return 0;
    }
    float scale = 1.0 / length;
    out[0] = in[0] * scale;
    out[1] = in[1] * scale;
    out[2] = in[2] * scale;
    return length;
}

static inline void ScaleVector(float* v, float scale) {
    v[0] *= scale;
    v[1] *= scale;
    v[2] *= scale;
}

void ClientEffects::ClientSpawnDirectionalMovingEffectObjects(EffectObject* source) {
    EffectMedia* media = ClientLookupMedia(65, -1, 0, 1);
    CHECK_MEDIA(media, "Media", 793);
    CHECK_MEDIA(media->type == 1, "Media->MediaType == eMT_Effector", 794);
    for (int i = 0; i < 50; ++i) {
        float direction[3];
        if (NormalizeDirection(g_shockDirections[i], direction) < 0.0001)
            break;
        EffectObject* wave = ClientAllocateOrReuseObject();
        CHECK_MEDIA(wave, "objl", 803);
        wave->storedEffector = media->handle;
        wave->kind = 10;
        wave->born = time;
        wave->expires = wave->born + 1;
        CopyVector(source->base, wave->previous);
        CopyVector(source->base, wave->base);
        CopyVector(source->base, wave->pose.origin);
        CopyVector(direction, wave->velocity);
        ScaleVector(wave->velocity, 1250);
        wave->trajectory = 3;
        wave->start = time;
        wave->bounces = 0;
    }
}

#undef CHECK_MEDIA
