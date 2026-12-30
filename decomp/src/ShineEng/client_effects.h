#ifndef SHINE_CLIENT_EFFECTS_H
#define SHINE_CLIENT_EFFECTS_H

#include "console_variables.h"
#include "sound_dispatch.h"
#include "static_arrays.h"
#include "guard.h"

// Private views of the client objects. Offsets refer to the 32-bit build.
struct EffectAnimation {
    struct Layer { int active, fields04[15]; };
    int field00, model, fields08[3];
    Layer layers[4];
    int overrides[40];
};

struct EffectPose { float origin[3], axis[3][3]; };
struct EffectObject {
    int id;
    float origin2[6];
    int storedEffector, flags;
    unsigned lightColor;
    int field28;
    float roll;
    int field30, kind, effects, trajectory;
    float start, duration, base[3], velocity[3], gravity;
    int angleKind;
    float angleStart, angleDuration, angles[3], spin[3];
    unsigned char fields88[4], modelGroup[8], model, model2, modelEffect, boneEffect, spawnCount, weapon;
    signed char switchWeapon;
    unsigned char loopSound, fields9c[12];
    int groundObject, powerups;
    unsigned char nextState[0xb0];
    EffectPose pose;
    float renderAngles[3];
    EffectAnimation animation;
    int flags350;
    void* effector;
    int field358;
    float born, expires;
    float decay, updatedAt;
    float pickupTime, painTime;
    float stepTime;
    int painToggle;
    float firedAt;
    int snapshotEvent, fields384[3];
    float previous[3];
    float velocityHistory[3], previousTime;
    unsigned animFlags;
    unsigned char valid, interpolate, weaponBone, weaponModel;
    short weaponId, pendingWeapon;
    EffectObject* ownerView;
    int bounces, field3c0, field3c4, savedModel;
    short field3cc, field3ce;
    float bounce;
    int mark, markSize, sound, fields3e0[8];

    void* ClientTraceHitSurfaceMaterial(float*, float*, float*, float*);
    void EffectEntityUpdateEffector(int);
    void ClientEvaluateObjectRenderTransform();
    void ClientInterpolateSnapshotObjectTransform();
    void UpdateClientEntityEffectorAndSound(int);
    void ClientUpdateAndQueueSnapshotObject(int);
    void ClientUpdateWeaponProjectileObject(int index);
    void UpdateBouncingModelObject();
    void UpdateBouncingRadialEffectObject();
    void UpdateMovingRadialEffectObject();
    void ClientDrawObjectRadialEffect();
    void ClientDrawProjectileRadialEffect();
};

struct EffectPlayer {
    int fields00[4], moveType;
    unsigned char fields14[0xa4 - 0x14];
    float origin[3];
    unsigned char fieldsb0[0x124 - 0xb0];
    float angles[3];
    int fields130[13];
    short stats[16], fields184[48], ammo[16];
    int fields204[11];
    EffectAnimation animation;
    int fields3e4[3], buttons;
    unsigned char fields3f4[0x67c - 0x3f4];
};

struct PredictionEntity {
    int fields00[7];
    float origin[3];
    int fields28[9];
    float health;
    unsigned char fields50[0x33c - 0x50], model, fields33d[0x1b];
    EffectPlayer* player;
};

struct EffectItem {
    int fields00[6];
    const char *model, *viewModel;
    int fields20[2];
    const char* icon;
    int field2c;
    const char* ammo;
    int fields34[7], viewModelIndex, fields54[4];
};

struct WeaponMedia {
    int initialized;
    EffectItem* item;
    int viewModel, model, fields10[2];
    float center[3];
    int field24;
    float flash[4];
    int sounds[4], icon, ammoIcon, ammoModel, projectile, flySound;
    void (*trail)(EffectObject*, WeaponMedia*);
    float lightRadius, light[4];
    int field74;
    void (*eject)(EffectObject*);
    float trailRadius, trailTime;
    int fields84[2];
};

struct EffectFrame {
    int x, y, width, height, field10;
    float fovX, fovY, origin[3], angles[3], axis[3][3];
};

struct EffectRGBA {
    unsigned char r, g, b, a;
};
struct EffectTint { float value[4]; };
struct EffectSprite {
    EffectSprite *next, *previous;
    float born, expires, frameTime, inverseDuration;
    int count;
    short handles[16];
    int altCount;
    short altHandles[16];
    float baseAngle, color[4], alternate[4];
    int trajectory;
    float start, duration, base[3], velocity[3];
    int fielda8;
    unsigned flags;
    float angle, radius, position[3], endPosition[3];
    EffectRGBA packed, altPacked;
    short handle, altHandle;
    int kind;
    float startWeight, endWeight, radiusRate;
    float controlA[3], controlB[3], velocityA[3], velocityB[3], accelA[3], accelB[3];
};
struct EffectTrace {
    int fields00[2];
    float fraction, end[3], normal[3];
    int fields24[6];
};
struct EffectMedia { int field00, handle, type; };
struct EffectSnapshot { int header[19]; EffectPlayer player; };

struct ClientEffects {
    unsigned char fields00[0x11b4];
    EffectSprite* freeSprites;
    EffectSprite *first, *last;
    EffectSprite sprites[384];
    unsigned char fields1dfc0[0x2b45c - 0x11c0 - sizeof(EffectSprite) * 384];
    EffectObject* view;
    unsigned char fields2b460[0x2b568 - 0x2b460];
    float lastFire, field2b56c, time;
    int fields2b574[5];
    EffectSnapshot* snapshot;
    unsigned char fields2b58c[0x42360 - 0x2b58c];
    EffectPlayer player;
    int field429dc;
    EffectObject* predicted;
    unsigned char fields429e4[12];
    unsigned** queuedSprites;
    int spriteCount, spriteCapacity;
    unsigned char fields429fc[0x58];
    int playerId;

    void ClientCalculateCenteredViewport();
    void ClientInitializeSpriteObjectPool();
    EffectSprite* ClientAllocateSpriteObject();
    int ClientMediaCollectVariantHandles(int, short*, int, int);
    void ClientSpawnVectorSpriteEffect(float*, float*, int);
    void ClientSpawnGibFragment(float*, float*, int, int);
    void ClientSpawnPlayerGibs(float*, int);
    void ClientUpdateCurvedSpriteEffect(EffectSprite*);
    void ClientFreeSpriteObject(EffectSprite*);
    void ClientQueueSprite(unsigned*);
    void ClientEvaluateTrajectory(int*, float, float*);
    void ClientQueueWeaponModelAndEffect(EffectObject*, EffectPlayer*, EffectObject*);
    void ClientUpdateLocalPlayerWeaponModel(EffectObject*);
    void ClientAddDynamicLight(float*, float, float*);
    int ResolveClientMediaModelResource(const char*);
    int ResolveRendererAssetHandle(const char*);
    int ClientLoadSoundIfNamed(const char*);
    void ClientResolveWeaponMedia(EffectItem*);
    void ClientInitializeWeaponMediaEntry(int);
    void ClientPrecacheWeaponMedia();
    EffectMedia* ClientLookupMedia(int, int, int, int);
    void ClientProjectSurfaceMark(int, float*, float*, float, float*, int, float, int);
    void ClientProjectObjectCollisionMark(EffectObject*, EffectTrace*);
    void ClientPlayObjectCollisionSound(EffectObject*, EffectTrace*);
    EffectObject* ClientAllocateOrReuseObject();
    void ClientSpawnType6ModelFragment(float*, float*, int);
    void ClientSpawnRandomizedModelFragments(float*, int, float*);
    void ClientSpawnSpriteTrailAlongSegment(float*, float*, float);
    void ClientSpawnEffectsAndContentsTrail(float*, float*, float*);
    EffectSprite* ClientCreateSpriteEffect(float*, int, int, float, float, float, float*);
    void ClientSpawnEffectObject(int, float*, float*, float*, int, int, int, int);
    void ClientPlaySound(int, int, int, int);
    void ClientSpawnSpriteEffectAndSound(float*, float*);
    void ClientSpawnRandomCurvedSpriteAndMark(float*, float*, float*);
    EffectSprite* ClientCreateCurvedSpriteEffect(float*, float*, float*, float*, float*, float*,
        float*, float*, float, float, float, float, float, EffectTint, EffectTint, int, int);
    void ClientSpawnDirectionalMovingEffectObjects(EffectObject*);
};

struct EffectModel {
    virtual void Slot00() = 0;
    virtual void Slot04() = 0;
    virtual void Slot08() = 0;
    virtual void Slot0c() = 0;
    virtual void Slot10() = 0;
    virtual void Slot14() = 0;
    virtual void Slot18() = 0;
    virtual void Slot1c() = 0;
    virtual void Slot20() = 0;
    virtual void Slot24() = 0;
    virtual void Slot28() = 0;
    virtual void Slot2c() = 0;
    virtual void Slot30() = 0;
    virtual void Slot34() = 0;
    virtual void Slot38() = 0;
    virtual void Slot3c() = 0;
    virtual void Slot40() = 0;
    virtual void Slot44() = 0;
    virtual void Slot48() = 0;
    virtual void Slot4c() = 0;
    virtual void Attachment(EffectObject*, const char*, float*) = 0;
    int fields04[64], handle, fields108[4];
    float mins[3], maxs[3];
};
struct EffectResource { int fields00[2], flags, fields0c[4], handle; };
struct EffectDisplay {
    int width, height;
#define EFFECT_SLOT(n) virtual void Slot##n() = 0
    EFFECT_SLOT(00); EFFECT_SLOT(04); EFFECT_SLOT(08); EFFECT_SLOT(0c);
    EFFECT_SLOT(10); EFFECT_SLOT(14); EFFECT_SLOT(18); EFFECT_SLOT(1c);
    EFFECT_SLOT(20); EFFECT_SLOT(24); EFFECT_SLOT(28); EFFECT_SLOT(2c);
    EFFECT_SLOT(30); EFFECT_SLOT(34); EFFECT_SLOT(38); EFFECT_SLOT(3c);
    EFFECT_SLOT(40); EFFECT_SLOT(44); EFFECT_SLOT(48); EFFECT_SLOT(4c);
    virtual EffectModel* LoadModel(const char*, int) = 0;
    virtual int IsReady() = 0;
    EFFECT_SLOT(58); EFFECT_SLOT(5c);
    EFFECT_SLOT(60); EFFECT_SLOT(64); EFFECT_SLOT(68); EFFECT_SLOT(6c);
    EFFECT_SLOT(70); EFFECT_SLOT(74); EFFECT_SLOT(78); EFFECT_SLOT(7c);
    EFFECT_SLOT(80); EFFECT_SLOT(84); EFFECT_SLOT(88); EFFECT_SLOT(8c);
    EFFECT_SLOT(90); EFFECT_SLOT(94); EFFECT_SLOT(98); EFFECT_SLOT(9c);
    EFFECT_SLOT(a0); EFFECT_SLOT(a4); EFFECT_SLOT(a8); EFFECT_SLOT(ac);
    EFFECT_SLOT(b0); EFFECT_SLOT(b4); EFFECT_SLOT(b8); EFFECT_SLOT(bc);
    EFFECT_SLOT(c0); EFFECT_SLOT(c4); EFFECT_SLOT(c8); EFFECT_SLOT(cc);
    EFFECT_SLOT(d0); EFFECT_SLOT(d4); EFFECT_SLOT(d8); EFFECT_SLOT(dc);
    EFFECT_SLOT(e0); EFFECT_SLOT(e4); EFFECT_SLOT(e8); EFFECT_SLOT(ec);
    EFFECT_SLOT(f0);
    virtual EffectResource* LoadEffector(const char*, int, int, int) = 0;
#undef EFFECT_SLOT
};

struct AppScreen {
    void InitializeScreenCommandsAndVariables();
    void ClientSetAndDrawLoadingText(const char* text, int slot, int draw, int color, int progress);
};
extern AppScreen g_appScreen;
extern int g_loadingProgress;
extern ClientEffects g_clientEffects;
extern EffectFrame g_effectFrame;
extern WeaponMedia g_weaponMedia[16];
extern EffectItem g_effectItems[];
extern EffectPlayer g_predictionPlayer;
extern PredictionEntity g_predictionEntity;
extern EffectObject* g_weaponOwner;
extern float g_serverSimTime, g_vectorOrigin[3];
extern int g_demoPlaying;
extern unsigned char g_attackButtons;
extern "C" {
extern int g_nEngine_frame_counter;
extern EffectDisplay* g_pIRender3D;
extern EffectModel*** g_modelTable;
extern NetworkCvar g_cvar_v_ThirdPerson, g_cvar_v_ThirdPersonAngle, g_cvar_v_ThirdPersonRange;
extern NetworkCvar g_cvar_v_DrawGun, g_cvar_v_writeavi, g_cvar_v_fov, g_cvar_v_zoomfov;
extern NetworkCvar g_cvar_v_Gun_X, g_cvar_v_Gun_Y, g_cvar_v_Gun_Z;
extern NetworkCvar g_cvar_v_RunPitch, g_cvar_v_RunRoll, g_cvar_v_BobPitch, g_cvar_v_BobRoll, g_cvar_v_BobUp;
extern NetworkCvar g_cvar_v_mViewKolbasa_aphases_accel, g_cvar_v_mViewKolbasa_avel_accel;
extern NetworkCvar g_cvar_v_mViewKolbasa_aconst_deccel, g_cvar_v_mViewKolbasa_a_deccel;
extern NetworkCvar g_cvar_viewsize, g_cvar_cg_cartridgeCaseTime;
extern NetworkCvar g_cvar_sv_gravity;
double __cdecl sqrt(double);
__declspec(dllimport) int __cdecl rand();
void* __cdecl memcpy(void*, const void*, unsigned);
void* __cdecl memset(void*, int, unsigned);
}
void __fastcall ClientQueueObjectUpTo1024(EffectObject*);
void AnglesToForwardRightUpVectors(const float*, float*, float*, float*);
void VectorToPitchYawAngles(const float*, float*);
void BuildPerpendicularVectorPair(const float*, float*, float*);
extern float g_effectIdentity[3][3];
void DispatchPlayerWeaponAction(PredictionEntity*);
void ClientWeaponFireAnimation(EffectObject*);
EffectItem* FindItemDefinitionByClassName(const char*);
void ClientSpawnProjectileSmokeTrail(EffectObject*, WeaponMedia*);
void ClientEjectShotgunShellCasing(EffectObject*);
void ClientEjectBulletShellCasing(EffectObject*);
int ClientPointContents(float*);
EffectTrace ClientTraceWorldAndSnapshotObjects(float*, float*, float*, float*, int, int, int);
struct TrajectoryEvaluator {
    void Evaluate(int*, float, float*);
    void EvaluateDelta(int*, float, float*);
};
extern TrajectoryEvaluator g_trajectoryEvaluator;
void BuildPerpendicularAxisWithRoll(float axis[3][3], float roll);

// The projectile call passes a velocity pointer in the sixth stack slot.
struct EffectAudio {
    int SoundDispatchLoadedEntryToBackend(int, int, int, int, float*, float*, int, int, int);
};
extern EffectAudio g_effectAudio;

typedef char CheckEffectObject[sizeof(EffectObject) == 0x400 ? 1 : -1];
typedef char CheckEffectSprite[sizeof(EffectSprite) == 0x134 ? 1 : -1];
typedef char CheckClientEffects[sizeof(ClientEffects) == 0x42a58 ? 1 : -1];
typedef char CheckEffectTrace[sizeof(EffectTrace) == 0x3c ? 1 : -1];
typedef char CheckEffectPlayer[sizeof(EffectPlayer) == 0x67c ? 1 : -1];
typedef char CheckWeaponMedia[sizeof(WeaponMedia) == 0x8c ? 1 : -1];
typedef char CheckEffectItem[sizeof(EffectItem) == 0x64 ? 1 : -1];
#endif
