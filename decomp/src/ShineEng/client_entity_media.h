#ifndef SHINE_CLIENT_ENTITY_MEDIA_H
#define SHINE_CLIENT_ENTITY_MEDIA_H

#include "startup.h"
#include "client_models.h"
#include "client_snapshot.h"

// Current and staged network states occupy consecutive 0xb0-byte records.
struct MediaSnapshotEntity {
    int number;
    float origin2[6];
    int effector, flags;
    unsigned char fields24[0x98 - 0x24];
    unsigned char spawnCount, weapon;
    signed char switchWeapon;
    unsigned char loopSound, fields9c[0xb0 - 0x9c];
};
struct ActiveSnapshot {
    unsigned flags;
    float serverTime;
    int field08;
    unsigned char areaMask[64];
    CPlayerState player;
    int count;
    MediaSnapshotEntity entities[256];
    int commandSequence, commands;
};
typedef char CheckMediaEntity[sizeof(MediaSnapshotEntity) == sizeof(SnapshotEntity) ? 1 : -1];
typedef char CheckActiveSnapshot[sizeof(ActiveSnapshot) == 0xb6d4 ? 1 : -1];
extern CNet g_networkMessages;
extern int g_eKey_dest;

struct ClientMediaVariant {
    char* name;
    int handle, MediaType, count;
};

struct SurfaceMark {
    SurfaceMark *previous, *next;
    float spawnTime;
    int handle, flags, cluster, batch, vertexCount;
    RibbonVertex vertices[10];
};

struct LightFade {
    unsigned char fields00[0x188];
    float normal[3];
    int field194, style;
    float start, end;
};
struct SurfaceLink {
    int fields00[3];
    LightFade* owner;
    int fields10[7];
    EffectObject* object;
    int field30;
};
// View of the surface tables in EngineSlvBspCollisionFields::fields178.
struct MediaSurfaceTables {
    unsigned char fields178[0x14];
    SurfaceLink* links;
    unsigned char fields190[0x18];
};
typedef char CheckSurfaceTables[sizeof(MediaSurfaceTables) ==
    sizeof(((EngineSlvBspCollisionFields*)0)->fields178) ? 1 : -1];
struct MediaClusterMethods : EngineSlvBspCollisionFields::Methods {
    EngineSlvBspCollisionFields::ClusterPvs clusterPhs;
};
struct SurfaceDescriptor {
    int field00, type, fields08[15], link, frame;
};
struct SurfaceEffect {
    int fields00[2], flags;
    unsigned char fields0c[0x110 - 12];
    SurfaceDescriptor* descriptor;
};
struct SurfaceHit {
    int first, count;
    SurfaceEffect* effect;
    SurfaceDescriptor* surface;
};
struct AnimatedStyle {
    LightFade* fadeOwner;
    EffectTint* frames;
    int count, capacity;
    EffectTint current;
};
struct MediaTrailNode { float pos[3]; MediaTrailNode* next; };
extern CEntity g_weaponPredictionEntity;
void* __cdecl operator new(unsigned, const char*);

// Typed view of CClientGame for the object lists and frame data.
struct ClientEntityMedia {
    int latestSnapshot;
    ClientMediaVariant* groups[101];
    CLightStyle* styles;
    int styleCount, styleCapacity;
    EffectTint colors[256];
    ShineArray lights;
    int colorTick, field11b4;
    unsigned char fields11b8[0x1dfc0 - 0x11b8];
    SurfaceMark* freeMarks;
    struct { SurfaceMark *previous, *next; } active;
    SurfaceMark marks[200];
    int objectLimit;
    EffectObject** objects;
    int objectCount, objectCapacity;
    EffectObject* view;
    float interpolation;
    float autoAngles[3], fastAngles[3], fields2b47c[3];
    float autoAxis[3][3], fields2b4ac[3], fastAxis[3][3];
    EffectObject** visible;
    int visibleCount, visibleCapacity;
    int thirdPerson, bobSide;
    float bobSpeed, bobSin;
    int field2b4f8, fields2b4fc[3];
    float damageAngles[3], damageOrigin[3], previousOrigin[3], previousVelocity[3];
    ShineArray trailNodes;
    MediaTrailNode* freeTrails;
    unsigned char fields2b548[8];
    float damageRoll, damagePitch;
    unsigned char fields2b558[8];
    float damageTime, field2b564, lastFire, field2b56c;
    float time;
    int field2b574;
    float oldTime;
    int clientFrame;
    float snapshotTime;
    int processed;
    ActiveSnapshot *snap, *nextSnap;
    ActiveSnapshot snapshots[2];
    int validPrediction;
    float physicsTime;
    int teleported, nextTeleported;
    float errorOrigin[3], errorTime, landChange, landTime;
    CPlayerState predictedState;
    int skipWorldObjects;
    EffectObject* predicted;
    EffectObject** scene;
    int sceneCount, sceneCapacity;
    unsigned** sprites;
    int spriteCount, spriteCapacity;
    ClientScoreEntry* scores;
    int fields42a00[2], gameActive, zoomed;
    float zoomTime;
    union {
        float sensitivity;
        int fields42a14[16];
    };
    int playerId, field42a58, field42a5c, maxClients, extraScores, fields42a68[5];
    float customFov;

    void ClientProcessVisibleSnapshotObjects();
    EffectObject* ClientSpawnEffectObject(int, float*, float*, float*, int, int, int, int);
    void ClientGameUpdateScene();
    void ClientUpdateViewWorldLeafAndAxes();
    void ClientQueueConsoleVariableSnapshot();
    // The calling code supplies this in ECX, including for the shared no-argument bodies.
    void RegisterClientVariableBatch_10014590();
    void RegisterClientVariableBatch_1000c8b0();
    void ClientGameResetAndPrecache();
    void ClientClearWeaponMediaCache();
    void ClientClearWeaponMediaInitializedFlags();
    void ClientUpdateScheduledThunderSounds();
    void ClientPrepareSnapshotObjectsForFrame();
    void ClientCalculateViewWeaponTransform(float*, float*);
    void ApplyFirstPersonViewOffsets();
    void ClientCalculateThirdPersonCamera(int);
    void ClientCalculateViewFieldOfView();
    void ClientBuildCameraView(float);
    void ClientQueueFirstPersonWeaponModel(EffectPlayer*);
    void ClientReflectObjectTrajectoryOnCollision(EffectObject*, ServerTraceResult*);
    void ClientAdjustObjectTrajectoryForCollision(EffectObject*, ServerTraceResult*);
    void ClientUpdateAnimatedColorTable();
    void ClientCopyGlobalVectorArrayRecords();
    void ClientInitializeMarkObjectPool();
    void ClientFreeMarkObject(SurfaceMark*);
    SurfaceMark* ClientAllocateMarkObject();
    void ClientRenderAndExpireMarks();
    void ClientTriggerSurfaceEffectAtPoint(SurfaceHit*, float*, float);
    ClientMediaVariant* ClientMediaGetVariant(int, int, int, int);
    void ClientMediaPrecacheEntry(ClientMediaVariant*);
    void ClientMediaRegisterGroup(ClientMediaVariant*, int, int);
    void ClientPrecacheGameMedia();
    int ClientIsPointInVisibleCluster(float*);
    int ClientIsClusterMarkedVisible(int);
    void ResetClientFrameStateAndNotifyRenderer();
    void ClientInitializeObjectAnimationState(CCObject*, int);
    void ClientResetSnapshotObjectInterpolation(EffectObject*);
    void ClientTransitionSnapshotObjectState(EffectObject*);
    void ClientInstallInitialSnapshot(ActiveSnapshot*);
    void ClientTransitionToNextSnapshot();
    EffectObject* ClientGetOrCreateObjectByNumber(int);
    void ClientStageNextSnapshot(ActiveSnapshot*);
    ActiveSnapshot* ClientReadNextAvailableSnapshot();
    void ClientAdvanceSnapshotsForTime();
    void NoOpCallback_10150920(int);
};

typedef char CheckClientEntityMedia[sizeof(ClientEntityMedia) == 0x42a80 ? 1 : -1];
typedef char CheckStyleLayout[sizeof(AnimatedStyle) == sizeof(CLightStyle) ? 1 : -1];
typedef char CheckSurfaceMark[sizeof(SurfaceMark) == 0x110 ? 1 : -1];
extern ClientEntityMedia g_entityMedia;
extern CLightStyle g_defaultLightStyles[256];
extern _iobuf* g_gameLog;
extern ShineEngineHost* g_dumpHost;
extern ClientRuntime g_clientRuntime;
extern InputHudView g_inputHud;
#define MEDIA_PARSER (*(ClientParser*)g_clientRuntime.parser)
void __fastcall ClientUpdateAndQueueSpriteEffects(ClientEffects*);
ServerTraceResult ClientTraceWorldAndSnapshotObjects(const float*, const float*, const float*, const float*, int, unsigned, int);
struct SurfaceResource { unsigned char fields00[0x118]; void* material; };
struct FrameDisplay : EffectDisplay {
    virtual void Slotf8() = 0;
    virtual void Slotfc() = 0;
    virtual void Slot100() = 0;
    virtual void ResetFrame() = 0;
};
struct ViewFrame : EffectFrame {
    int leaf, area, cluster, contents, environment;
    unsigned* visibility;
    int frame;
    float frameDelta, sceneTime;
    int flags;
    unsigned char* areaMask;
    EffectTint* lightStyles;
    int field88;
    int sceneCount;
    EffectObject** scene;
    int spriteCount;
    unsigned** sprites;
    int lightCount;
    void* lights;
};
extern ViewFrame g_viewFrame;
unsigned ClientGetSoundEnvironmentAtPoint(float*, int);
extern "C" {
extern _iobuf* g_pFileClientGameDump;
extern float g_flServer_game_time;
void EngineFreeIfNonNull(void*);
__declspec(dllimport) _iobuf* __cdecl fopen(const char*, const char*);
__declspec(dllimport) int __cdecl fprintf(_iobuf*, const char*, ...);
__declspec(dllimport) int __cdecl fflush(_iobuf*);
__declspec(dllimport) int __cdecl fclose(_iobuf*);
__declspec(dllimport) char* __cdecl _strtime(char*);
extern float g_flClient_realtime;
extern unsigned g_aFastSqrtMantissaTable[];
extern int g_nDeferred_scoreboard_queue_count;
extern ClientScoreEntry g_deferredScores[];
extern unsigned char g_abScoreboard_received_flags[];
double __cdecl fabs(double);
double __cdecl cos(double);
extern NetworkCvar g_cvar_cl_Console, g_cvar_cl_Menu;
extern ShineNetworkSocket* g_pClientConnection;
void __fastcall ClientResetLocalPlayerSnapshotObject(ClientEntityMedia*);
void ConsoleVariableBuildInfoString(int, char*);
void ConsoleVariableBuildModifiedInfoString(int, char*);
void VectorToEulerAngles(float*, float*);
extern NetworkCvar g_cvar_cg_NoMarks, g_cvar_cg_MarkTime;
extern NetworkCvar g_cvar_cg_ShowEvents, g_cvar_cg_IconItems, g_cvar_cg_BrassTrail, g_cvar_cg_SmokeTrail;
extern NetworkCvar g_cvar_cg_NoSplash, g_cvar_cg_NoShadows, g_cvar_cg_ShowInfo, g_cvar_cg_NoSound, g_cvar_cg_NoStepSounds;
void __fastcall EffectEntityReleaseEffector(EffectObject*);
void __fastcall ClientDispatchChangedSnapshotEvent(EffectObject*);
__declspec(dllimport) int __cdecl vfprintf(_iobuf*, const char*, char*);
__declspec(dllimport) char* __cdecl strncpy(char*, const char*, unsigned);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
unsigned __cdecl strlen(const char*);
extern ClientMediaVariant g_media0_targetspot_mrk[];
extern ClientMediaVariant g_media1_SmokeGrey0_sp[];
extern ClientMediaVariant g_media2_SmokeGrey0[];
extern ClientMediaVariant g_media3_PartGrey0[];
extern ClientMediaVariant g_media4_partExplGrenFire0[];
extern ClientMediaVariant g_media5_partExplGrenSmoke0[];
extern ClientMediaVariant g_media12_partExplGrenSpark0[];
extern ClientMediaVariant g_media7_partExplRocket0[];
extern ClientMediaVariant g_media8_partExplRocketSpark0[];
extern ClientMediaVariant g_media9_ExpN01[];
extern ClientMediaVariant g_media10_polyBeamBlaster0[];
extern ClientMediaVariant g_media13_ExpBlaster0[];
extern ClientMediaVariant g_media11_polyBeamMgun0[];
extern ClientMediaVariant g_media14_polyBeamSonic0[];
extern ClientMediaVariant g_media15_ExpSonic0[];
extern ClientMediaVariant g_media17_polyBloodExplode1[];
extern ClientMediaVariant g_media98_polyOilExplode1[];
extern ClientMediaVariant g_media18_markBloodFlow0[];
extern ClientMediaVariant g_media99_markOilFlow0[];
extern ClientMediaVariant g_media19_BloodMark0[];
extern ClientMediaVariant g_media88_OilMark0[];
extern ClientMediaVariant g_media22_ScreenBlood0[];
extern ClientMediaVariant g_media23_BloodTrail0[];
extern ClientMediaVariant g_media87_BloodTrail1[];
extern ClientMediaVariant g_media20_bullet_mrk[];
extern ClientMediaVariant g_media21_burn_med_mrk[];
extern ClientMediaVariant g_media16_partBreak0[];
extern ClientMediaVariant g_media24_gib1[];
extern ClientMediaVariant g_media26_gib9[];
extern ClientMediaVariant g_media27_gib4[];
extern ClientMediaVariant g_media25_gib2[];
extern ClientMediaVariant g_media28_gib3[];
extern ClientMediaVariant g_media84_gib5[];
extern ClientMediaVariant g_media78_head[];
extern ClientMediaVariant g_media80_hand[];
extern ClientMediaVariant g_media81_leg[];
extern ClientMediaVariant g_media79_body[];
extern ClientMediaVariant g_media82_elbow[];
extern ClientMediaVariant g_media83_shoulder[];
extern ClientMediaVariant g_media29_redflag[];
extern ClientMediaVariant g_media30_blueflag[];
extern ClientMediaVariant g_media32_GrenadeDebris[];
extern ClientMediaVariant g_media33_gib_sound[];
extern ClientMediaVariant g_media34_smtrail1_sp[];
extern ClientMediaVariant g_media35_dsThund1[];
extern ClientMediaVariant g_media36_StepWade[];
extern ClientMediaVariant g_media37_StepSlosh[];
extern ClientMediaVariant g_media38_StepLadder[];
extern ClientMediaVariant g_media39_waterBubble0[];
extern ClientMediaVariant g_media40_HBExpWave[];
extern ClientMediaVariant g_media41_HBExp1[];
extern ClientMediaVariant g_media42_HBExp2[];
extern ClientMediaVariant g_media43_HBFly[];
extern ClientMediaVariant g_media44_HBBeam2[];
extern ClientMediaVariant g_media53_jumppad_1[];
extern ClientMediaVariant g_media48_jump[];
extern ClientMediaVariant g_media45_sand_jump[];
extern ClientMediaVariant g_media46_pain_8[];
extern ClientMediaVariant g_media47_pain_1[];
extern ClientMediaVariant g_media49_water_in[];
extern ClientMediaVariant g_media50_water_out[];
extern ClientMediaVariant g_media51_water_un[];
extern ClientMediaVariant g_media52_gasp[];
extern ClientMediaVariant g_media55_pain25[];
extern ClientMediaVariant g_media56_pain50[];
extern ClientMediaVariant g_media57_pain75[];
extern ClientMediaVariant g_media58_pain100[];
extern ClientMediaVariant g_media59_death1[];
extern ClientMediaVariant g_media54_spawn[];
extern ClientMediaVariant g_media60_rl_expl_2[];
extern ClientMediaVariant g_media62_expl[];
extern ClientMediaVariant g_media61_player_underwater[];
extern ClientMediaVariant g_media63_WakeMark[];
extern ClientMediaVariant g_media64_ShadowMark[];
extern ClientMediaVariant g_media65_ShockWave[];
extern ClientMediaVariant g_media66_Cartridge[];
extern ClientMediaVariant g_media67_brass[];
extern ClientMediaVariant g_media68_expl[];
extern ClientMediaVariant g_media69_PlSprUnconnect[];
extern ClientMediaVariant g_media70_PlSprInMenu[];
extern ClientMediaVariant g_media71_PlSprInConsole[];
extern ClientMediaVariant g_media72_PlSprTalk[];
extern ClientMediaVariant g_media73_PlSprPause[];
extern ClientMediaVariant g_media74_PlSprFriend[];
extern ClientMediaVariant g_media6_HB_Mark[];
extern ClientMediaVariant g_media75_player_spawn[];
extern ClientMediaVariant g_media76_tele_out[];
extern ClientMediaVariant g_media77_HBfly_trail[];
extern ClientMediaVariant g_media85_SonicProjectile[];
extern ClientMediaVariant g_media86_SonicCloud[];
extern ClientMediaVariant g_media89_SonicPreShot[];
extern ClientMediaVariant g_media90_weretflag[];
extern ClientMediaVariant g_media92_redretflag[];
extern ClientMediaVariant g_media91_blueretflag[];
extern ClientMediaVariant g_media93_wecapflag[];
extern ClientMediaVariant g_media95_redcap[];
extern ClientMediaVariant g_media94_bluecap[];
extern ClientMediaVariant g_media96_drown[];
extern ClientMediaVariant g_media97_gurp1[];
extern ClientMediaVariant g_media100_PulserRibbon[];
}

#endif
