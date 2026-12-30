#include "eng_types.h"
#include "client_animation.h"
#include "item_defs.h"
#include "world_collision.h"
#include "animation_defs.h"

struct PlayerModel {
    virtual void Slot00();
    virtual void Slot04();
    virtual void Slot08();
    virtual void Slot0c();
    virtual int Dispatch(void*, char*, unsigned, int, int, int, int, CSmdActionFrameEvent*, void*, float, int);
    virtual void Update(void*, void*, float);
    virtual void UpdateServer(void*, void*, float);
    virtual int Clear(void*, int);
    virtual void Slot20();
    virtual void Slot24();
    virtual void Slot28();
    virtual void Slot2c();
    virtual void Slot30();
    virtual void Slot34();
    virtual void Slot38();
    virtual void Slot3c();
    virtual void Slot40();
    virtual void Slot44();
    virtual int BoneGroup(int);
    virtual void Slot4c();
    virtual void Slot50();
    virtual void Slot54();
    virtual void Slot58();
    virtual int FindBone(char*);
};

struct ClientMediaVariant {
    char* name;
    int handle, MediaType, count;
};

struct PlayerSnapshot {
    unsigned char fields00[0x4c];
    CPlayerState ps;
};

struct ClientSpriteObject;
// Partial view of the CClientGame singleton used by the player routines.
struct ClientAnimationGame {
    void ClientPlayEntitySoundByMediaId(int, int, int, int);
    ClientMediaVariant* ClientMediaGetVariant(int, int, int, int);
    ClientSpriteObject* ClientCreateSpriteEffect(float*, int, unsigned, float, float, float, float*);
    void ClientProjectSurfaceMark(int, float*, float*, float, float*, unsigned, float, int);
    void ClientInitializeObjectAnimationState(CCObject*, int);

    unsigned char fields00[0x2b450];
    CCObject** objects;
    unsigned char fields2b454[0x2b588 - 0x2b454];
    PlayerSnapshot* snapshot;
    unsigned char fields2b58c[0x42340 - 0x2b58c];
    int resetLocalPlayer;
};

struct ClientFrameView {
    unsigned char fields00[0x1c];
    float origin[3], angles[3];
};

extern float g_vectorOrigin[3];
void AnglesToForwardRightUpVectors(const float*, float*, float*, float*);
ServerTraceResult ClientTraceWorldAndSnapshotObjects(const float*, const float*, const float*,
                                                    const float*, int, unsigned, int);

extern "C" {
double __cdecl sqrt(double);
double __cdecl fabs(double);
void* __cdecl memset(void*, int, unsigned);
#pragma intrinsic(sqrt, fabs, memset)

extern char*** g_modelTable;
extern ClientAnimationGame g_ClientGame;
extern int g_nClient_steparound_anim_slot, g_nClient_frame_count, g_nClient_player_entity_num;
extern int g_nClient_third_person;
extern float g_afWaist_fire_rotation_angles[3], g_afClient_death_camera_angles[3];
extern ClientFrameView g_OGLRenderFrameInput;
extern CCObject* g_pClient_predicted_player;
extern CPlayerState g_Temp_weapon_predict_ps, g_sClient_predicted_ps;
extern CEntity g_Temp_weapon_predict_entity;
extern CClientAnimDescriptor g_aClient_player_death_anim_descriptors[];
int ClientDispatchModelAnimationDescriptor(CClientAnimDescriptor*, void*, CSmdModelAnimState*, int);
int ClearModelAnimationSlotsByMask(CSmdModelAnimState*, int, int);
int ClientPointContents(float*);

#define WEAPON_ANIMS(weapon) \
    extern CClientAnimDescriptor g_sAnimDesc_CL3P_Switch_##weapon##_Holster; \
    extern CClientAnimDescriptor g_sAnimDesc_CL3P_Switch_##weapon##_Draw; \
    extern CClientAnimDescriptor g_sAnimDesc_CL3P_Staying_##weapon##_Loop; \
    extern CClientAnimDescriptor g_sAnimDesc_CL3P_Running_##weapon##_Transition; \
    extern CClientAnimDescriptor g_sAnimDesc_CL3P_Running_##weapon##_Loop; \
    extern CClientAnimDescriptor g_sAnimDesc_CL3P_Firing_##weapon##_Transition; \
    extern CClientAnimDescriptor g_sAnimDesc_CL3P_Firing_##weapon##_Loop
WEAPON_ANIMS(Pistol);
WEAPON_ANIMS(MachineGun);
WEAPON_ANIMS(Shotgun);
WEAPON_ANIMS(GLauncher);
WEAPON_ANIMS(Rifle);
WEAPON_ANIMS(RLauncher);
WEAPON_ANIMS(Hyperblaster);
WEAPON_ANIMS(Sonic);
#undef WEAPON_ANIMS

extern CClientAnimDescriptor g_sAnimDesc_CL3P_StepAroundRight_Legs, g_sAnimDesc_CL3P_StepAroundLeft_Legs;
extern CClientAnimDescriptor g_sAnimDesc_CL3P_Running_Legs_Transition, g_sAnimDesc_CL3P_Running_Legs_Loop;
extern CClientAnimDescriptor g_sAnimDesc_CL3P_Walking_Legs_Loop;
extern CClientAnimDescriptor g_sAnimDesc_CL3P_WalkBack_Legs_Transition, g_sAnimDesc_CL3P_WalkBack_Legs_Loop;
extern CClientAnimDescriptor g_sAnimDesc_CL3P_Staying_Legs_Transition, g_sAnimDesc_CL3P_Staying_Legs_Loop;
extern CClientAnimDescriptor g_sAnimDesc_CL3P_Jumping_Legs_Transition, g_sAnimDesc_CL3P_Jumping_Legs_Main;
extern CClientAnimDescriptor g_sAnimDesc_CL3P_Swimming_Legs;

#define MODEL(i) ((PlayerModel*)(*g_modelTable)[i])
#define COPY3(dst, src) do { (dst)[0] = (src)[0]; (dst)[1] = (src)[1]; (dst)[2] = (src)[2]; } while (0)
#define CLEAR(mask) ClearModelAnimationSlotsByMask(&obj->anim, mask, obj->modelIndex)
#define PLAY(name) ClientDispatchModelAnimationDescriptor(&g_sAnimDesc_CL3P_##name, obj, &obj->anim, obj->modelIndex)

// Switch and fire-reset use 8 for Sonic. The other actions use 7.
#define WEAPON_CASES(action, phase, sonic, result) \
    case 1: result PLAY(action##_MachineGun_##phase); break; \
    case 2: result PLAY(action##_Shotgun_##phase); break; \
    case 3: result PLAY(action##_GLauncher_##phase); break; \
    case 4: result PLAY(action##_Rifle_##phase); break; \
    case 5: result PLAY(action##_RLauncher_##phase); break; \
    case 6: result PLAY(action##_Hyperblaster_##phase); break; \
    case sonic: result PLAY(action##_Sonic_##phase); break; \
    default: result PLAY(action##_Pistol_##phase); break

#define BONE(name, id, group) \
    int id = MODEL(obj->modelIndex)->FindBone(name); \
    int group = MODEL(obj->modelIndex)->BoneGroup(id)

struct PlayerScore {
    unsigned char fields00[0x110];
    int team, field114, clientIndex;
};

struct WakeVertex {
    float position[3];
    unsigned color;
    float s, t;
};

// Only the two device calls made by the client effects below.
struct ClientEffectDevice {
    struct Methods {
        void* beforeId[0x38 / 4];
        int (ClientEffectDevice::*getId)();
        void* beforePolygon[(0x108 - 0x3c) / 4];
        void (ClientEffectDevice::*submitPolygon)(int, int, WakeVertex*);
    } *methods;
};

extern ClientEffectDevice* g_pIRender3D;
extern ShineEngineHost* g_pEngineHost;
extern NetworkCvar g_cvar_cg_NoShadows, g_cvar_cg_NoSplash;
extern NetworkCvar* g_pCvar_r_shadows;
extern int g_nCached_renderer_id_for_shadows;
extern int g_nGame_paused, g_nClient_game_type, g_nScoreboard_max_clients, g_nScoreboard_max_bots;
extern PlayerScore* g_pScoreboard_entries;
extern PlayerSnapshot* g_pClient_active_snap;
extern int g_nClient_frame_media_pool_count, g_nClient_frame_media_pool_frame;
extern CCObject g_aClient_frame_media_objects[8];
extern float g_flClient_game_time;
void __fastcall ClientQueueObjectUpTo1024(CCObject*);
void __fastcall ClientUpdatePlayerModelAnimation(CCObject*);
void __fastcall ClientEmitPlayerFlagTrailEffects(CCObject*);
void __fastcall ClientUpdateMovementSurfaceSounds(CCObject*);

#define MEDIA_ASSERT(test, line) \
    if (!(test)) g_pEngineHost->ErrorFormatted("Assert: Shine fatal error <%s>. Module: <%s>. Line: %d", \
        #test, "F:\\prejects\\shine2\\ShineDll\\engine\\client\\ClientGame\\CGPlayer.cpp", line)
enum { eMT_Effector = 1, eMT_Model = 3 };

void CCObject::QueueClientFrameMediaObject(int mediaId) {
    if (g_nClient_frame_media_pool_frame != g_nClient_frame_count) {
        g_nClient_frame_media_pool_frame = g_nClient_frame_count;
        g_nClient_frame_media_pool_count = 0;
    } else if (g_nClient_frame_media_pool_count >= 8) {
        return;
    }
    ClientMediaVariant* Media = g_ClientGame.ClientMediaGetVariant(mediaId, 0, 1, 1);
    MEDIA_ASSERT(Media, 120);
    MEDIA_ASSERT(Media->MediaType == eMT_Model, 121);
    CCObject* obj = &g_aClient_frame_media_objects[g_nClient_frame_media_pool_count++];
    obj->modelIndex = Media->handle;
    obj->anim.slots[0].action = 0;
    float yaw[3], right[3];
    // The carrier supplies only its orientation here. The attached model
    // uses the interpolated position and a separate yaw for its own axes.
    ClientObjectTransform carrier;
    yaw[0] = 0;
    yaw[1] = angleBase[1];
    yaw[2] = 0;
    AnglesToForwardRightUpVectors(yaw, carrier.axis[0], right, carrier.axis[2]);
    carrier.axis[1][0] = g_vectorOrigin[0] - right[0];
    carrier.axis[1][1] = g_vectorOrigin[1] - right[1];
    carrier.axis[1][2] = g_vectorOrigin[2] - right[2];
    float* dest = obj->transform.origin;
    dest[0] = transform.origin[0] - carrier.axis[0][0] * 10;
    dest[1] = transform.origin[1] - carrier.axis[0][1] * 10;
    dest[2] = transform.origin[2] - carrier.axis[0][2] * 10;
    obj->transform.origin[2] += 16;
    yaw[1] += 45;
    COPY3(obj->angles, yaw);
    AnglesToForwardRightUpVectors(yaw, obj->transform.axis[0], right, obj->transform.axis[2]);
    obj->transform.axis[1][0] = g_vectorOrigin[0] - right[0];
    obj->transform.axis[1][1] = g_vectorOrigin[1] - right[1];
    obj->transform.axis[1][2] = g_vectorOrigin[2] - right[2];
    if (objectId == g_nClient_player_entity_num && !g_nClient_third_person)
        obj->renderFlags |= 0x8000000;
    else
        obj->renderFlags = 0;
    ClientQueueObjectUpTo1024(obj);
}

void CCObject::ClientEmitEntitySpriteEffect(int effect) {
    float point[3], color[4];
    if (objectId != g_nClient_player_entity_num) {
        COPY3(point, transform.origin);
        point[2] += 70;
    } else {
        COPY3(point, g_OGLRenderFrameInput.origin);
        point[2] += 15;
    }
    color[0] = 0.988235f;
    color[1] = 0.988235f;
    color[2] = 0.988235f;
    color[3] = 1;
    g_ClientGame.ClientCreateSpriteEffect(point, effect, 0x1000, 0.1f, 0, 10, color);
}

void __fastcall ClientEmitPlayerStatusSprite(CCObject* obj) {
    if (obj->renderFlags & 0x20000) return;
    if (obj->renderFlags & 8) obj->ClientEmitEntitySpriteEffect(0x45);
    else if (obj->renderFlags & 2) obj->ClientEmitEntitySpriteEffect(0x46);
    else if (obj->renderFlags & 1) obj->ClientEmitEntitySpriteEffect(0x47);
    else if (g_nGame_paused) obj->ClientEmitEntitySpriteEffect(0x49);
    else if (obj->renderFlags & 4) obj->ClientEmitEntitySpriteEffect(0x48);
    else if ((g_nClient_game_type & 0x7f) >= 3 && obj->objectId != g_nClient_player_entity_num) {
        int i = 0;
        int count = g_nScoreboard_max_bots + g_nScoreboard_max_clients;
        for (; i < count; ++i)
            if (g_pScoreboard_entries[i].clientIndex == obj->objectId) break;
        if (i != count && g_pClient_active_snap->ps.persistent[1] == g_pScoreboard_entries[i].team)
            obj->ClientEmitEntitySpriteEffect(0x4a);
    }
}

int CCObject::ClientProjectObjectShadowMark(float* groundZ) {
    float end[3], mins[3] = {-15, -15, 0}, maxs[3] = {15, 15, 2}, color[4];
    if ((g_pIRender3D->*g_pIRender3D->methods->getId)() != g_nCached_renderer_id_for_shadows) {
        g_nCached_renderer_id_for_shadows = (g_pIRender3D->*g_pIRender3D->methods->getId)();
        g_pCvar_r_shadows = ConsoleVariableFindByName("r_shadows");
    }
    if (g_pCvar_r_shadows && g_pCvar_r_shadows->integerValue)
        g_cvar_cg_NoShadows.ConsoleVariableSetStringValue("1");
    *groundZ = 0;
    if (g_cvar_cg_NoShadows.integerValue) return 0;
    if (powerups & 0x20) return 0;
    if (objectId != g_nClient_player_entity_num) {
        COPY3(end, transform.origin);
        end[2] -= 128;
    } else {
        COPY3(end, g_OGLRenderFrameInput.origin);
        end[2] -= 183;
    }
    ServerTraceResult trace;
    trace = ClientTraceWorldAndSnapshotObjects(transform.origin, mins, maxs, end, (int)this, 0x103, 0);
    if (trace.fraction == 1.0) return 0;
    *groundZ = trace.endPosition[2] + 1;
    float fade = 1.0 - trace.fraction;
    ClientMediaVariant* Media = g_ClientGame.ClientMediaGetVariant(0x40, -1, 1, 1);
    MEDIA_ASSERT(Media, 273);
    MEDIA_ASSERT(Media->MediaType == eMT_Effector, 274);
    color[0] = fade;
    color[1] = fade;
    color[2] = fade;
    color[3] = 1;
    g_ClientGame.ClientProjectSurfaceMark(Media->handle, trace.endPosition, trace.plane.normal,
                                         angles[1], color, 0, 34, 1);
    return 1;
}

void __fastcall ClientEmitPlayerMuzzleOrWaterEffect(CCObject* obj) {
    if (g_cvar_cg_NoSplash.integerValue) return;
    float bottom[3], top[3];
    COPY3(bottom, obj->transform.origin);
    bottom[2] += 4;
    if (!(ClientPointContents(bottom) & 0x38)) return;
    COPY3(top, obj->transform.origin);
    top[2] += 55;
    if (ClientPointContents(top) & 0x38) return;
    ServerTraceResult trace = ClientTraceWorldAndSnapshotObjects(top, 0, 0, bottom, 0, 0x38, 0);
    if (trace.fraction == 1) return;
    WakeVertex v[4];
    float* pos = trace.endPosition;
    v[0].position[2] = pos[2];
    v[0].position[0] = pos[0] - 32;
    v[0].position[1] = pos[1] - 32;
    v[0].s = 0;
    v[0].t = 0;
    v[0].color = -1;
    v[1].position[2] = pos[2];
    v[1].position[0] = pos[0] - 32;
    v[1].position[1] = pos[1] + 32;
    v[1].s = 0;
    v[1].t = 1;
    v[1].color = -1;
    v[2].position[2] = pos[2];
    v[2].position[0] = pos[0] + 32;
    v[2].position[1] = pos[1] + 32;
    v[2].s = 1;
    v[2].t = 1;
    v[2].color = -1;
    v[3].position[2] = pos[2];
    v[3].position[0] = pos[0] + 32;
    v[3].position[1] = pos[1] - 32;
    v[3].s = 1;
    v[3].t = 0;
    v[3].color = -1;
    ClientMediaVariant* Media = g_ClientGame.ClientMediaGetVariant(0x3f, -1, 1, 1);
    MEDIA_ASSERT(Media, 354);
    MEDIA_ASSERT(Media->MediaType == eMT_Effector, 355);
    (g_pIRender3D->*g_pIRender3D->methods->submitPolygon)(Media->handle, 4, v);
}

void __fastcall ClientUpdatePlayerObjectEffects(CCObject* obj) {
    if (obj->objectId == g_pClient_active_snap->ps.clientEntityIndex) {
        if (!g_nClient_third_person) obj->renderFlags |= 0x2000;
        else obj->renderFlags &= ~0x2000;
    }
    float* delta = obj->velocity;
    if (obj->previousTime != 0) {
        delta[0] = obj->transform.origin[0] - obj->previousOrigin[0];
        delta[1] = obj->transform.origin[1] - obj->previousOrigin[1];
        delta[2] = obj->transform.origin[2] - obj->previousOrigin[2];
        float rate = 1.0 / (g_flClient_game_time - obj->previousTime);
        obj->velocity[0] = rate * delta[0];
        obj->velocity[1] = rate * delta[1];
        obj->velocity[2] = rate * delta[2];
    } else {
        obj->velocity[0] = obj->velocity[1] = obj->velocity[2] = 0;
    }
    ClientUpdatePlayerModelAnimation(obj);
    if (obj->weaponModel) obj->renderFlags |= 0x1000;
    else obj->renderFlags &= ~0x1000;
    ClientEmitPlayerFlagTrailEffects(obj);
    ClientUpdateMovementSurfaceSounds(obj);
    ClientEmitPlayerStatusSprite(obj);
    float groundZ;
    obj->ClientProjectObjectShadowMark(&groundZ);
    ClientEmitPlayerMuzzleOrWaterEffect(obj);
    obj->angles[0] = 0;
    ClientQueueObjectUpTo1024(obj);
    COPY3(obj->previousOrigin, obj->transform.origin);
    obj->previousTime = g_flClient_game_time;
}


void ClientAnimationGame::ClientInitializeObjectAnimationState(CCObject* obj, int) {
    if (!(obj->animFlags & 0x800)) {
        CLEAR(-1);
        obj->weaponId = obj->weapon;
        obj->pendingWeapon = -1;
        ClientStartStandingLegAnimationIfAllowed(obj);
        ClientSelectWeaponAnimationForMovement(obj, 0, 1);
        ClientUpdateWeaponAttachmentState(obj);
    }
}

void __fastcall ClientResetLocalPlayerSnapshotObject(ClientAnimationGame* game) {
    game->resetLocalPlayer = 1;
    ClientResetObjectAnimationAndEffects(game->objects[game->snapshot->ps.clientEntityIndex]);
}

void ClientResetObjectAnimationAndEffects(CCObject* obj) {
    if (!obj) return;
    obj->animFlags = (obj->animFlags & ~0xb00) | 0x10;
    obj->weaponId = 0;
    obj->pendingWeapon = -1;
    g_ClientGame.ClientPlayEntitySoundByMediaId(-1, obj->objectId, 0x36, 0);
    g_ClientGame.ClientInitializeObjectAnimationState(obj, -1);
    obj->EffectEntityAssignEffectorFromMedia(0x4b, 1, 1);
    if (obj->objectId == g_nClient_player_entity_num) {
        memset(&g_Temp_weapon_predict_ps, 0, sizeof(g_Temp_weapon_predict_ps));
        memset(&g_Temp_weapon_predict_entity, 0, sizeof(g_Temp_weapon_predict_entity));
        g_Temp_weapon_predict_ps.stats[1] = -1;
        g_Temp_weapon_predict_ps.pendingWeapon = -1;
        g_Temp_weapon_predict_ps.stats[2] = 0;
    }
}

void ClientResetTorsoAndWaistBoneOverrides(CCObject* obj) {
    int neck = MODEL(obj->modelIndex)->FindBone("Neck");
    int waist = MODEL(obj->modelIndex)->FindBone("Waist");
    int n = MODEL(obj->modelIndex)->BoneGroup(neck);
    int w = MODEL(obj->modelIndex)->BoneGroup(waist);
    if (w >= 0) {
        obj->boneOverrides[w].bone = waist;
        obj->boneOverrides[w].angles[0] = 0;
        obj->boneOverrides[w].angles[1] = 0;
    }
    if (n >= 0) {
        obj->boneOverrides[n].bone = neck;
        obj->boneOverrides[n].angles[0] = 0;
        obj->boneOverrides[n].angles[2] = 0;
    }
}

int ClientGetObjectWeaponId(CCObject* obj) {
    return obj->weaponId;
}

int ClientGetObjectPendingWeaponId(CCObject* obj) {
    return obj->pendingWeapon;
}

static inline void SetAttachment(CCObject* obj, int weapon) {
    if (weapon >= 0 && weapon <= 14) {
        obj->weaponModel = g_items[weapon].handsIndex;
        if (obj->weaponModel > 0) {
            obj->weaponBone = MODEL(obj->modelIndex)->FindBone("Weapon");
            if (obj->weaponBone > 0)
                obj->renderFlags |= 0x1000;
            else
                obj->renderFlags &= ~0x1000;
        }
    } else {
        obj->weaponModel = 0;
        obj->renderFlags &= ~0x1000;
    }
}

void ClientUpdateWeaponAttachmentState(CCObject* obj) {
    SetAttachment(obj, ClientGetObjectWeaponId(obj));
}

void ClientSetWeaponAttachmentFromPending(CCObject* obj) {
    SetAttachment(obj, ClientGetObjectPendingWeaponId(obj));
}

void ClientStartWeaponSwitchAnimation(CCObject* obj) {
    CLEAR(-1);
    ClientSelectLocomotionAnimation(obj);
    switch (ClientGetObjectWeaponId(obj)) {
        WEAPON_CASES(Switch, Holster, 8, (void));
    }
}

void ClientStartWeaponDrawAnimation(CCObject* obj) {
    CLEAR(-1);
    ClientSelectLocomotionAnimation(obj);
    switch (ClientGetObjectPendingWeaponId(obj)) {
        WEAPON_CASES(Switch, Draw, 8, (void));
    }
}

void ClientOnWeaponHolsterAnimComplete(CCObject* obj) {
    ClientSetWeaponAttachmentFromPending(obj);
    ClientStartWeaponDrawAnimation(obj);
}

void ClientOnWeaponDrawAnimComplete(CCObject* obj) {
    if (obj->pendingWeapon >= 0) {
        obj->weaponId = obj->pendingWeapon;
        obj->pendingWeapon = -1;
    } else {
        obj->weaponId = 0;
    }
    ClientSelectWeaponAnimationForMovement(obj, obj->anim.slots[0].flags & 0x200, 1);
    ClientUpdateWeaponAttachmentState(obj);
}

float CalculatePlayerAimAngleDelta(CCObject* obj) {
    float view = obj->angles[1];
    float legs = obj->legsAngles[1];
    // Only the opposite heading is truncated. The delta retains fractional degrees.
    float opposite = ((int)legs + 180) % 360;
    if (legs < 180) {
        if (view > legs) {
            if (view < opposite) return view - legs;
            return -((360 - view) + legs);
        }
        goto direct;
    } else {
        if (view >= legs) goto direct;
        if (view > opposite) goto direct;
        return (360 - legs) + view;
    }
direct:
    return view - legs;
}

void ClientUpdateWaistAndTorsoAim(CCObject* obj) {
    int neck = MODEL(obj->modelIndex)->FindBone("Neck");
    int waist = MODEL(obj->modelIndex)->FindBone("Waist");
    int n = MODEL(obj->modelIndex)->BoneGroup(neck);
    int w = MODEL(obj->modelIndex)->BoneGroup(waist);
    obj->boneOverrides[w].bone = waist;
    obj->boneOverrides[n].bone = neck;
    float delta = CalculatePlayerAimAngleDelta(obj);
    if (fabs(delta) >= 45.0) {
        if (delta < 0)
            ClientStartStepAroundRightAnimation(obj);
        else
            ClientStartStepAroundLeftAnimation(obj);
    } else {
        obj->boneOverrides[w].angles[0] = -delta * 0.75;
        obj->boneOverrides[n].angles[0] = -delta * 0.75;
    }
    obj->boneOverrides[w].angles[1] = -obj->angles[0] * 0.75;
    obj->boneOverrides[n].angles[2] = -obj->angles[0] * 0.75;
}

void ClientAdvanceTorsoAimYawAndClearBones(CCObject* obj) {
    float delta = CalculatePlayerAimAngleDelta(obj);
    obj->legsAngles[1] += delta / (obj->anim.slots[g_nClient_steparound_anim_slot - 1].rangeEnd -
                                  obj->anim.slots[g_nClient_steparound_anim_slot - 1].currentFrame);
    MODEL(obj->modelIndex)->FindBone("Neck");
    MODEL(obj->modelIndex)->FindBone("Waist");
}

void ClientStartStepAroundRightAnimation(CCObject* obj) {
    int slot = PLAY(StepAroundRight_Legs);
    if (slot) {
        obj->anim.slots[slot - 1].frameTime *= 0.5;
        g_nClient_steparound_anim_slot = slot;
    }
}

void ClientStartStepAroundLeftAnimation(CCObject* obj) {
    int slot = PLAY(StepAroundLeft_Legs);
    if (slot) {
        obj->anim.slots[slot - 1].frameTime *= 0.5;
        g_nClient_steparound_anim_slot = slot;
    }
}

void ClientOnStepAroundLegsAnimComplete(CCObject* obj) {
    COPY3(obj->legsAngles, obj->angles);
    ClientStartStandingLegAnimationIfAllowed(obj);
}

void ClientStartStandingLegAnimation(CCObject* obj) {
    ClientResetHipBoneOverrides(obj);
    int slot = PLAY(Staying_Legs_Transition);
    if (slot)
        obj->anim.slots[slot - 1].frameTime *= 0.5;
}

void ClientStartStandingLegAnimationIfAllowed(CCObject* obj) {
    if (!(obj->anim.actionFlags & 0x1000)) {
        int slot = PLAY(Staying_Legs_Loop);
        if (slot) {
            obj->anim.slots[slot - 1].frameTime *= 2;
            ClientSelectWeaponAnimationForMovement(obj, 0, 0);
        }
    }
}

void ClientStartRunningLegAnimation(CCObject* obj) {
    int slot = PLAY(Running_Legs_Transition);
    if (slot)
        obj->anim.slots[slot - 1].frameTime *= 0.5;
}

void ClientOnRunningLegsStartComplete(CCObject* obj) {
    if (ClientGetObjectPendingWeaponId(obj) < 0)
        CLEAR(-1);
    int slot = PLAY(Running_Legs_Loop);
    if (slot) {
        obj->anim.slots[slot - 1].frameTime *= 0.75;
        ClientSelectWeaponAnimationForMovement(obj, 1, 0);
    }
}

static inline float Speed(float* v) {
    return sqrt(v[0]*v[0] + v[1]*v[1] + v[2]*v[2]);
}

void ClientCheckStopRunningLegsAnim(CCObject* obj) {
    if (Speed(obj->velocity) < 30.0)
        ClientStartStandingLegAnimation(obj);
}

void ClientOnWalkingLegsStartComplete(CCObject* obj) {
    if (ClientGetObjectPendingWeaponId(obj) < 0)
        CLEAR(-1);
    PLAY(Walking_Legs_Loop);
    ClientSelectWeaponAnimationForMovement(obj, 0, 0);
}

void ClientCheckStopWalkingLegsAnim(CCObject* obj) {
    if (Speed(obj->velocity) < 5.0)
        ClientStartStandingLegAnimation(obj);
}

void ClientStartWalkBackwardLegAnimation(CCObject* obj) {
    PLAY(WalkBack_Legs_Transition);
}

void ClientOnWalkBackLegsStartComplete(CCObject* obj) {
    if (ClientGetObjectPendingWeaponId(obj) < 0)
        CLEAR(-1);
    PLAY(WalkBack_Legs_Loop);
    ClientSelectWeaponAnimationForMovement(obj, 0, 0);
}

void ClientResetWaistBoneOverride(CCObject* obj) {
    BONE("Waist", waist, w);
    obj->boneOverrides[w].bone = waist;
    obj->boneOverrides[w].angles[0] = 0;
    obj->boneOverrides[w].angles[1] = 0;
    obj->boneOverrides[w].angles[2] = 0;
}

void ClientResetHipBoneOverrides(CCObject* obj) {
    BONE("RightHip", right, r);
    obj->boneOverrides[r].bone = right;
    obj->boneOverrides[r].angles[1] = 0;
    BONE("LeftHip", left, l);
    obj->boneOverrides[l].bone = left;
    obj->boneOverrides[l].angles[1] = 0;
}

void ClientStartJumpingLegAnimation(CCObject* obj) {
    int slot = PLAY(Jumping_Legs_Transition);
    if (slot)
        obj->anim.slots[slot - 1].frameTime *= 0.5;
}

void ClientOnJumpingLegsStartComplete(CCObject* obj) {
    if (ClientGetObjectPendingWeaponId(obj) < 0)
        CLEAR(-1);
    int slot = PLAY(Jumping_Legs_Main);
    if (slot) {
        obj->anim.slots[slot - 1].frameTime *= 0.8;
        ClientSelectWeaponAnimationForMovement(obj, 0, 0);
    }
}

void ClientStartSwimmingAnimation(CCObject* obj) {
    PLAY(Swimming_Legs);
}

void ClientStartStandingWeaponAnimation(CCObject* obj) {
    ClientResetWaistBoneOverride(obj);
    CLEAR(2);
    switch (ClientGetObjectWeaponId(obj)) {
        WEAPON_CASES(Staying, Loop, 7, (void));
    }
}

void ClientStartRunningWeaponAnimation(CCObject* obj) {
    if (!obj->anim.slots[1].action) {
        ClientStartRunningWeaponAnimationReset(obj);
        return;
    }
    obj->anim.slots[1].events = 0;
    obj->anim.slots[1].frameTime = 0;
    int slot;
    switch (ClientGetObjectWeaponId(obj)) {
        WEAPON_CASES(Running, Transition, 7, slot =);
    }
    if (slot)
        obj->anim.slots[slot - 1].frameTime *= 0.5;
}

void ClientStartRunningWeaponAnimationReset(CCObject* obj) {
    CLEAR(2);
    ClientResetWaistBoneOverride(obj);
    int slot;
    switch (ClientGetObjectWeaponId(obj)) {
        WEAPON_CASES(Running, Loop, 7, slot =);
    }
    if (slot)
        obj->anim.slots[slot - 1].frameTime *= 0.75;
}

static inline void SetFiringWaist(CCObject* obj) {
    BONE("Waist", waist, w);
    obj->boneOverrides[w].bone = waist;
    COPY3(obj->boneOverrides[w].angles, g_afWaist_fire_rotation_angles);
}

void ClientStartWeaponFireAnimation(CCObject* obj) {
    int weapon = ClientGetObjectPendingWeaponId(obj);
    if (weapon < 0)
        weapon = ClientGetObjectWeaponId(obj);
    obj->animFlags |= (g_nClient_frame_count & 1) ? 0x1000 : 0x2000;
    int slot;
    switch (weapon) {
        WEAPON_CASES(Firing, Transition, 7, slot =);
    }
    if (slot) {
        obj->anim.slots[slot - 1].frameTime *= 0.8;
        if (obj->anim.slots[0].flags & 0x200)
            SetFiringWaist(obj);
    }
}

void HandleClientFiringFrameEvent(CCObject* obj) {
    if (!(obj->animFlags & 4))
        ClientSelectWeaponAnimationForMovement(obj, obj->anim.slots[0].flags & 0x200, 0);
}

void ClientStartWeaponFireAnimationReset(CCObject* obj) {
    CLEAR(2);
    int weapon = ClientGetObjectPendingWeaponId(obj);
    if (weapon < 0)
        weapon = ClientGetObjectWeaponId(obj);
    int slot;
    switch (weapon) {
        WEAPON_CASES(Firing, Loop, 8, slot =);
    }
    if (slot)
        obj->anim.slots[slot - 1].frameTime *= 0.8;
}

void ClientSelectWeaponAnimationForMovement(CCObject* obj, int moving, int force) {
    if (!force && ClientGetObjectPendingWeaponId(obj) >= 0) return;
    CLEAR(2);
    if (obj->animFlags & 4) {
        if (moving)
            SetFiringWaist(obj);
        else
            ClientResetWaistBoneOverride(obj);
        ClientStartWeaponFireAnimationReset(obj);
    } else if (moving)
        ClientStartRunningWeaponAnimation(obj);
    else
        ClientStartStandingWeaponAnimation(obj);
}

void ClientStartRunningWithNegativeHipOffset(CCObject* obj) {
    BONE("RightHip", right, r);
    obj->boneOverrides[r].bone = right;
    obj->boneOverrides[r].angles[1] = -30;
    BONE("LeftHip", left, l);
    obj->boneOverrides[l].bone = left;
    obj->boneOverrides[l].angles[1] = -30;
    ClientStartRunningLegAnimation(obj);
}

void ClientStartRunningWithPositiveHipOffset(CCObject* obj) {
    BONE("RightHip", right, r);
    obj->boneOverrides[r].bone = right;
    obj->boneOverrides[r].angles[1] = 30;
    BONE("LeftHip", left, l);
    obj->boneOverrides[l].bone = left;
    obj->boneOverrides[l].angles[1] = 30;
    ClientStartRunningLegAnimation(obj);
}

void ClientSelectLocomotionAnimation(CCObject* obj) {
    float velocity[3], point[3];
    float yaw = obj->angles[1];
    obj->legsAngles[1] = yaw;
    obj->legsAngles[0] = 0;
    obj->legsAngles[2] = 0;
    COPY3(velocity, obj->velocity);
    COPY3(point, obj->transform.origin);
    point[2] += 48;
    if (ClientPointContents(point) & 0x20) {
        ClientStartSwimmingAnimation(obj);
        return;
    }
    velocity[2] = 0;
    if (Speed(velocity) <= 5.0) {
        ClientStartStandingLegAnimation(obj);
        return;
    }
    int dir = obj->objectId == g_nClient_player_entity_num ?
              g_sClient_predicted_ps.moveDirection : (int)obj->origin2[4];
    if (!dir)
        ClientStartRunningLegAnimation(obj);
    else if (dir == 4)
        ClientStartWalkBackwardLegAnimation(obj);
    else if (dir >= 1 && dir <= 3)
        ClientStartRunningWithPositiveHipOffset(obj);
    else if (dir >= 5 && dir <= 7)
        ClientStartRunningWithNegativeHipOffset(obj);
    else
        ClientStartStandingLegAnimation(obj);
}

void ClientUpdateDeathCameraAngles(CCObject* obj) {
    if (obj->objectId == g_nClient_player_entity_num) {
        g_afClient_death_camera_angles[2] += 2;
        g_afClient_death_camera_angles[0] -= 1.1;
        g_afClient_death_camera_angles[1] += 1.4;
        if (!g_nClient_third_person)
            COPY3(g_OGLRenderFrameInput.angles, g_afClient_death_camera_angles);
    }
}

void ClientOnDeathAnimComplete(CCObject* obj) {
    obj->anim.slots[0].completionCallback = 0;
    if (!(obj->animFlags & 0x10))
        obj->animFlags |= 0x800;
}

void ClientStartPlayerDeathAnimation(CCObject* obj, int deathType) {
    CCObject* predicted = 0;
    if (obj->objectId == g_nClient_player_entity_num)
        predicted = g_pClient_predicted_player;
    obj->animFlags = (obj->animFlags & ~0x10) | 0x900;
    if (predicted)
        COPY3(g_afClient_death_camera_angles, g_OGLRenderFrameInput.angles);
    obj->weaponId = obj->pendingWeapon = -1;
    if (predicted) obj = predicted;
    CLEAR(-1);
    ClientResetHipBoneOverrides(obj);
    ClientResetTorsoAndWaistBoneOverrides(obj);
    ClientDispatchModelAnimationDescriptor(&g_aClient_player_death_anim_descriptors[deathType],
                                           obj, &obj->anim, obj->modelIndex);
}
}
