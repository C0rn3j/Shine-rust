#include "entity_client.h"
#include "network_schedule.h"
#include "world_collision.h"
#include "server_movement.h"

// Only the state, socket and player state are needed for outgoing messages.
struct CClient {
    int state, active;
    unsigned char fields08[0x20 - 8];
    ShineNetworkSocket* connection;
    unsigned char fields24[0x2048 - 0x24];
    CPlayerState* playerState;
    unsigned char fields204c[0xf6f8 - 0x204c];
};
typedef char CheckMovementClient[sizeof(CClient) == 0xf6f8 ? 1 : -1];
typedef char CheckMovementTrace[sizeof(ServerTraceResult) == 60 ? 1 : -1];

// Virtual call at +0xac is specific to entity type 41.
struct LinkedClientEntity : CEntity {
    virtual void Slot9c();
    virtual void Slota0();
    virtual void Slota4();
    virtual void Slota8();
    virtual void UpdateLinkedClient();
};

// CSObjectParser layout with the virtual destructor used by the map loader.
struct ServerMapParser {
    ServerMapParser();
    virtual ~ServerMapParser();
    void Reset();
    char* ParseBlock(char*);
    int count;
    char className[256];
    struct { char key[256], value[256]; } pairs[128];
};
typedef char CheckMapParser[sizeof(ServerMapParser) == sizeof(CSObjectParser) ? 1 : -1];

struct MapEntity : CEntity {
    void ApplyMapKeyValuePairs(ServerMapParser*);
};

struct ServerGameServices {
    char* ResolveEntityModelOrInlineName(char*);
    int ServerFindOrPrecacheSoundIndex(char*);
    int ServerAllocateObjectIndex();
    CEntity* ServerCreateAndLinkObjectByClassName(char*);
    int GameRulesGetCurrentType();
    void PlaySound(CEntity*, int, const char*, int, float);
};

struct SpawnEntry {
    char* name;
    void (__cdecl* spawn)(CEntity*);
};
struct PushedState {
    CEntity* entity;
    float origin[3], angles[3], yaw;
};
typedef char CheckPushedState[sizeof(PushedState) == 32 ? 1 : -1];

extern CNet g_networkMessages;
extern float g_vectorOrigin[3];
void NormalizeThreeAngles(float*);
float UnpackAngle16BitToDegrees(float);
void AnglesToForwardRightUpVectors(const float*, float*, float*, float*);

extern "C" {
extern ServerGameServices g_serverServices;
extern ShineSizeBuffer g_entityStrings;
extern ShineEngineHost* g_pEngineHost;
extern CClient* g_pServer_clients;
extern CPlayerState* g_pClient_weapon_predict_ps;
extern CEntity** g_ppServer_entities;
extern int g_nServer_max_clients, g_nNum_server_entities, g_nMax_server_entities;
extern int g_serverState, g_nLevel_freeze_players, g_nextUniqueId;
extern int* g_freeEntitySlots;
extern int g_freeSlotCursor;
extern float g_flServer_game_time;
extern float g_flServer_prev_game_time;
extern double g_dEngine_frame_delta_sec;
extern unsigned g_dwFloat_nan_exponent_mask;
extern CEntity* g_pPush_blocker;
extern PushedState g_aPushed_entities[1024], *g_pPushed_stack_top;
extern void (__cdecl* g_pfnClient_init_callback)(CEntity*);
extern void (__cdecl* g_pfnClient_end_server_frame)(CEntity*);
unsigned __cdecl strlen(const char*);
int __cdecl strcmp(const char*, const char*);
unsigned char* __cdecl SizeBufferFindCString(ShineSizeBuffer*, const char*);
void* __cdecl SizeBufferGetSpace(ShineSizeBuffer*, int);
void __cdecl TriggerEntityAreaTouches(CEntity*);
double __cdecl sqrt(double);
}

extern "C" {
extern NetworkCvar g_cvar_new_game_test;
static char sv_maxvelocityName[] = "sv_maxvelocity";
static char sv_maxvelocityDefault[] = "2000";
NetworkCvar g_cvar_sv_maxvelocity = {sv_maxvelocityName, sv_maxvelocityDefault, 0};

static char sv_gravityName[] = "sv_gravity";
static char sv_gravityDefault[] = "800";
NetworkCvar g_cvar_sv_gravity = {sv_gravityName, sv_gravityDefault, 516};

static char sv_nostepName[] = "sv_nostep";
NetworkCvar g_cvar_sv_nostep = {sv_nostepName, "0", 0};

static char sv_laddercontrolName[] = "sv_laddercontrol";
static char sv_laddercontrolDefault[] = "0.33";
NetworkCvar g_cvar_sv_laddercontrol = {sv_laddercontrolName, sv_laddercontrolDefault, 0};

static char sv_floor_stopvelocityName[] = "sv_floor_stopvelocity";
static char sv_floor_stopvelocityDefault[] = "100";
NetworkCvar g_cvar_sv_floor_stopvelocity = {sv_floor_stopvelocityName, sv_floor_stopvelocityDefault, 0};

static char sv_SpeedName[] = "sv_Speed";
static char sv_SpeedDefault[] = "320";
NetworkCvar g_cvar_sv_Speed = {sv_SpeedName, sv_SpeedDefault, 0};

extern NetworkCvar g_cvar_w_sonicmaxdamage;
extern NetworkCvar g_cvar_w_sonicinitdamageradius;
extern NetworkCvar g_cvar_w_sonicmaxquakeamplitude;
extern NetworkCvar g_cvar_w_sonicquakewavelength;
extern NetworkCvar g_cvar_w_sonicquake_h_waveamplitude;
extern NetworkCvar g_cvar_w_sonicpreparebuhhhtime;
extern NetworkCvar g_cvar_w_sonic_gamma_of_wind;
extern NetworkCvar g_cvar_w_sonic_life_time;
extern NetworkCvar g_cvar_w_sonicmaxwindspeed;
extern NetworkCvar g_cvar_w_sonicmaxshockwavedamage;
extern NetworkCvar g_cvar_w_sonicdamagecloudradius;
extern NetworkCvar g_cvar_w_soniccloudmaxdamage;
extern NetworkCvar g_cvar_w_ssonic_speed;
extern NetworkCvar g_cvar_w_volume_buhh_write_debud_tga;
extern NetworkCvar g_cvar_w_sonic_shot_size;
extern NetworkCvar g_cvar_w_max_lead_dist;
extern NetworkCvar g_cvar_w_lead_dist_factor;
extern NetworkCvar g_cvar_w_run_spread;
extern NetworkCvar g_cvar_tct_critical_piersing;
extern NetworkCvar g_cvar_tct_piersing_damage;
extern NetworkCvar g_cvar_tct_piersing_factor;
extern NetworkCvar g_cvar_tct_medipack_power;
extern NetworkCvar g_cvar_tct_medipack_piersing_factor;
extern NetworkCvar g_cvar_tct_medipack_damage_factor;
extern NetworkCvar g_cvar_tct_drop_of_blood;
extern NetworkCvar g_cvar_tct_healthitem_in_tactical;
extern NetworkCvar g_cvar_tct_self_radius_damage_factor;
extern NetworkCvar g_cvar_tct_buhhh_kick_factor;
extern NetworkCvar g_cvar_tct_knockback_factor;
extern NetworkCvar g_cvar_tct_max_organ_damage;
extern NetworkCvar g_cvar_tct_max_organ_piersing;
extern NetworkCvar g_cvar_bot_damage_factor;
extern NetworkCvar g_cvar_bodyque_time;
extern NetworkCvar g_cvar_w_machinegun_damage;
extern NetworkCvar g_cvar_w_machinegun_kick;
extern NetworkCvar g_cvar_w_machinegun_hspread;
extern NetworkCvar g_cvar_w_machinegun_vspread;
extern NetworkCvar g_cvar_w_shotgun_damage;
extern NetworkCvar g_cvar_w_shotgun_kick;
extern NetworkCvar g_cvar_w_shotgun_nlead;
extern NetworkCvar g_cvar_w_shotgun_hspread;
extern NetworkCvar g_cvar_w_shotgun_vspread;
extern NetworkCvar g_cvar_w_rifle_damage;
extern NetworkCvar g_cvar_w_rifle_kick;
extern NetworkCvar g_cvar_w_rifle_delay;
extern NetworkCvar g_cvar_w_pistol_damage;
extern NetworkCvar g_cvar_w_pistol_kick;
extern NetworkCvar g_cvar_w_pistol_hspread;
extern NetworkCvar g_cvar_w_pistol_vspread;
extern NetworkCvar g_cvar_w_hyperblaster_damage;
extern NetworkCvar g_cvar_w_hyperblaster_kick;
extern NetworkCvar g_cvar_w_blaster_speed;
extern NetworkCvar g_cvar_w_missile_damage;
extern NetworkCvar g_cvar_w_missile_damage_radius;
extern NetworkCvar g_cvar_w_missile_size;
extern NetworkCvar g_cvar_w_missile_speed;
extern NetworkCvar g_cvar_w_grenade_damage;
extern NetworkCvar g_cvar_w_grenade_damage_radius;
extern NetworkCvar g_cvar_w_grenade_size;
extern NetworkCvar g_cvar_w_grenade_speed;
extern NetworkCvar g_cvar_w_grenade_delay;
extern NetworkCvar g_cvar_ai_create_debug_markers;
extern NetworkCvar g_cvar_ai_write_bot_log;
extern NetworkCvar g_cvar_ai_trace_stats;
extern NetworkCvar g_cvar_ai_accuracy_correct;
extern NetworkCvar g_cvar_ai_create_MGM_links;
extern NetworkCvar g_cvar_ai_fasttrace;
extern NetworkCvar g_cvar_ai_write_bot_errors;
extern NetworkCvar g_cvar_ai_write_bot_output;
extern NetworkCvar g_cvar_ai_event_logout;
extern NetworkCvar g_cvar_ai_sentence_logout;
extern NetworkCvar g_cvar_ai_objective_logout;
extern NetworkCvar g_cvar_ai_ophistory;
extern NetworkCvar g_cvar_ai_besttrace;
extern NetworkCvar g_cvar_i_Respawn_Armor;
extern NetworkCvar g_cvar_i_Team_Weapon;
extern NetworkCvar g_cvar_i_Respawn_Health;
extern NetworkCvar g_cvar_i_Respawn_Ammo;
extern NetworkCvar g_cvar_i_Respawn_Holdable;
extern NetworkCvar g_cvar_i_Respawn_Megalealth;
extern NetworkCvar g_cvar_i_Respawn_MediPack;
extern NetworkCvar g_cvar_i_Respawn_PowerUp;
extern NetworkCvar g_cvar_i_Respawn_Weapon;
extern NetworkCvar g_cvar_i_Respawn_RLauncher;
extern NetworkCvar g_cvar_i_Respawn_Sonic;
extern NetworkCvar g_cvar_sv_ambient_volume;
}

void ServerMovement::RegisterGameVariableBatch_1004a740() {
    g_cvar_new_game_test.ConsoleVariableRegister();
    g_cvar_sv_maxvelocity.ConsoleVariableRegister();
    g_cvar_sv_gravity.ConsoleVariableRegister();
    g_cvar_sv_nostep.ConsoleVariableRegister();
    g_cvar_sv_laddercontrol.ConsoleVariableRegister();
    g_cvar_sv_floor_stopvelocity.ConsoleVariableRegister();
    g_cvar_sv_Speed.ConsoleVariableRegister();
    g_cvar_w_sonicmaxdamage.ConsoleVariableRegister();
    g_cvar_w_sonicinitdamageradius.ConsoleVariableRegister();
    g_cvar_w_sonicmaxquakeamplitude.ConsoleVariableRegister();
    g_cvar_w_sonicquakewavelength.ConsoleVariableRegister();
    g_cvar_w_sonicquake_h_waveamplitude.ConsoleVariableRegister();
    g_cvar_w_sonicpreparebuhhhtime.ConsoleVariableRegister();
    g_cvar_w_sonic_gamma_of_wind.ConsoleVariableRegister();
    g_cvar_w_sonic_life_time.ConsoleVariableRegister();
    g_cvar_w_sonicmaxwindspeed.ConsoleVariableRegister();
    g_cvar_w_sonicmaxshockwavedamage.ConsoleVariableRegister();
    g_cvar_w_sonicdamagecloudradius.ConsoleVariableRegister();
    g_cvar_w_soniccloudmaxdamage.ConsoleVariableRegister();
    g_cvar_w_ssonic_speed.ConsoleVariableRegister();
    g_cvar_w_volume_buhh_write_debud_tga.ConsoleVariableRegister();
    g_cvar_w_sonic_shot_size.ConsoleVariableRegister();
    g_cvar_w_max_lead_dist.ConsoleVariableRegister();
    g_cvar_w_lead_dist_factor.ConsoleVariableRegister();
    g_cvar_w_run_spread.ConsoleVariableRegister();
    g_cvar_tct_critical_piersing.ConsoleVariableRegister();
    g_cvar_tct_piersing_damage.ConsoleVariableRegister();
    g_cvar_tct_piersing_factor.ConsoleVariableRegister();
    g_cvar_tct_medipack_power.ConsoleVariableRegister();
    g_cvar_tct_medipack_piersing_factor.ConsoleVariableRegister();
    g_cvar_tct_medipack_damage_factor.ConsoleVariableRegister();
    g_cvar_tct_drop_of_blood.ConsoleVariableRegister();
    g_cvar_tct_healthitem_in_tactical.ConsoleVariableRegister();
    g_cvar_tct_self_radius_damage_factor.ConsoleVariableRegister();
    g_cvar_tct_buhhh_kick_factor.ConsoleVariableRegister();
    g_cvar_tct_knockback_factor.ConsoleVariableRegister();
    g_cvar_tct_max_organ_damage.ConsoleVariableRegister();
    g_cvar_tct_max_organ_piersing.ConsoleVariableRegister();
    g_cvar_bot_damage_factor.ConsoleVariableRegister();
    g_cvar_bodyque_time.ConsoleVariableRegister();
    g_cvar_w_machinegun_damage.ConsoleVariableRegister();
    g_cvar_w_machinegun_kick.ConsoleVariableRegister();
    g_cvar_w_machinegun_hspread.ConsoleVariableRegister();
    g_cvar_w_machinegun_vspread.ConsoleVariableRegister();
    g_cvar_w_shotgun_damage.ConsoleVariableRegister();
    g_cvar_w_shotgun_kick.ConsoleVariableRegister();
    g_cvar_w_shotgun_nlead.ConsoleVariableRegister();
    g_cvar_w_shotgun_hspread.ConsoleVariableRegister();
    g_cvar_w_shotgun_vspread.ConsoleVariableRegister();
    g_cvar_w_rifle_damage.ConsoleVariableRegister();
    g_cvar_w_rifle_kick.ConsoleVariableRegister();
    g_cvar_w_rifle_delay.ConsoleVariableRegister();
    g_cvar_w_pistol_damage.ConsoleVariableRegister();
    g_cvar_w_pistol_kick.ConsoleVariableRegister();
    g_cvar_w_pistol_hspread.ConsoleVariableRegister();
    g_cvar_w_pistol_vspread.ConsoleVariableRegister();
    g_cvar_w_hyperblaster_damage.ConsoleVariableRegister();
    g_cvar_w_hyperblaster_kick.ConsoleVariableRegister();
    g_cvar_w_blaster_speed.ConsoleVariableRegister();
    g_cvar_w_missile_damage.ConsoleVariableRegister();
    g_cvar_w_missile_damage_radius.ConsoleVariableRegister();
    g_cvar_w_missile_size.ConsoleVariableRegister();
    g_cvar_w_missile_speed.ConsoleVariableRegister();
    g_cvar_w_grenade_damage.ConsoleVariableRegister();
    g_cvar_w_grenade_damage_radius.ConsoleVariableRegister();
    g_cvar_w_grenade_size.ConsoleVariableRegister();
    g_cvar_w_grenade_speed.ConsoleVariableRegister();
    g_cvar_w_grenade_delay.ConsoleVariableRegister();
    g_cvar_ai_create_debug_markers.ConsoleVariableRegister();
    g_cvar_ai_write_bot_log.ConsoleVariableRegister();
    g_cvar_ai_trace_stats.ConsoleVariableRegister();
    g_cvar_ai_accuracy_correct.ConsoleVariableRegister();
    g_cvar_ai_create_MGM_links.ConsoleVariableRegister();
    g_cvar_ai_fasttrace.ConsoleVariableRegister();
    g_cvar_ai_write_bot_errors.ConsoleVariableRegister();
    g_cvar_ai_write_bot_output.ConsoleVariableRegister();
    g_cvar_ai_event_logout.ConsoleVariableRegister();
    g_cvar_ai_sentence_logout.ConsoleVariableRegister();
    g_cvar_ai_objective_logout.ConsoleVariableRegister();
    g_cvar_ai_ophistory.ConsoleVariableRegister();
    g_cvar_ai_besttrace.ConsoleVariableRegister();
    g_cvar_i_Respawn_Armor.ConsoleVariableRegister();
    g_cvar_i_Team_Weapon.ConsoleVariableRegister();
    g_cvar_i_Respawn_Health.ConsoleVariableRegister();
    g_cvar_i_Respawn_Ammo.ConsoleVariableRegister();
    g_cvar_i_Respawn_Holdable.ConsoleVariableRegister();
    g_cvar_i_Respawn_Megalealth.ConsoleVariableRegister();
    g_cvar_i_Respawn_MediPack.ConsoleVariableRegister();
    g_cvar_i_Respawn_PowerUp.ConsoleVariableRegister();
    g_cvar_i_Respawn_Weapon.ConsoleVariableRegister();
    g_cvar_i_Respawn_RLauncher.ConsoleVariableRegister();
    g_cvar_i_Respawn_Sonic.ConsoleVariableRegister();
    g_cvar_sv_ambient_volume.ConsoleVariableRegister();
}

extern "C" {
static char spawn_player_start[] = "player_start";
void __cdecl SpawnPlayerStartStub(CEntity*);
static char spawn_info_player_start[] = "info_player_start";
static char spawn_info_player_intermission[] = "info_player_intermission";
static char spawn_info_player_start2[] = "info_player_start2";
static char spawn_info_player_deathmatch[] = "info_player_deathmatch";
static char spawn_info_player_team1[] = "info_player_team1";
static char spawn_info_player_team2[] = "info_player_team2";
static char spawn_player_start1[] = "player_start1";
static char spawn_player_start2[] = "player_start2";
static char spawn_player_start3[] = "player_start3";
static char spawn_player_start4[] = "player_start4";
static char spawn_player_start5[] = "player_start5";
static char spawn_player_start6[] = "player_start6";
static char spawn_player_start7[] = "player_start7";
static char spawn_worldspawn[] = "worldspawn";
void __cdecl Spawn_worldspawn(CEntity*);
static char spawn_light[] = "light";
void __cdecl Spawn_light(CEntity*);
static char spawn_planet[] = "planet";
void __cdecl SpawnEffectorEntity(CEntity*);
static char spawn_path_corner[] = "path_corner";
void __cdecl SpawnPathCornerEntity(CEntity*);
static char spawn_trigger_multiple[] = "trigger_multiple";
void __cdecl InitializeTriggerMultipleEntity(CEntity*);
void __cdecl SpawnWallGibModelEntity(CEntity*);
static char spawn_mot_model[] = "mot_model";
void __cdecl SpawnMiscModelEntity(CEntity*);
static char spawn_trigger_once[] = "trigger_once";
void __cdecl Spawn_trigger_once(CEntity*);
static char spawn_trigger_relay[] = "trigger_relay";
void __cdecl Spawn_trigger_relay(CEntity*);
static char spawn_trigger_hurt[] = "trigger_hurt";
void __cdecl SpawnTriggerHurtEntity(CEntity*);
static char spawn_trigger_delay[] = "trigger_delay";
void __cdecl SpawnTriggerDelayEntity(CEntity*);
static char spawn_target_portal[] = "target_portal";
void __cdecl Spawn_target_portal(CEntity*);
static char spawn_func_portal[] = "func_portal";
void __cdecl SpawnMiscPortalEntity(CEntity*);
static char spawn_client_effect[] = "client_effect";
void __cdecl SpawnMiscEffectorEntity(CEntity*);
static char spawn_map_effect[] = "map_effect";
void __cdecl SpawnMapEffectEntity(CEntity*);

// The two map_effect rows and the null sentinel are present in the DLL.
SpawnEntry g_spawnTable[] = {
    {spawn_player_start, SpawnPlayerStartStub},
    {spawn_info_player_start, SpawnPlayerStartStub},
    {spawn_info_player_intermission, SpawnPlayerStartStub},
    {spawn_info_player_start2, SpawnPlayerStartStub},
    {spawn_info_player_deathmatch, SpawnPlayerStartStub},
    {spawn_info_player_team1, SpawnPlayerStartStub},
    {spawn_info_player_team2, SpawnPlayerStartStub},
    {spawn_player_start1, SpawnPlayerStartStub},
    {spawn_player_start2, SpawnPlayerStartStub},
    {spawn_player_start3, SpawnPlayerStartStub},
    {spawn_player_start4, SpawnPlayerStartStub},
    {spawn_player_start5, SpawnPlayerStartStub},
    {spawn_player_start6, SpawnPlayerStartStub},
    {spawn_player_start7, SpawnPlayerStartStub},
    {spawn_worldspawn, Spawn_worldspawn},
    {spawn_light, Spawn_light},
    {spawn_planet, SpawnEffectorEntity},
    {spawn_path_corner, SpawnPathCornerEntity},
    {spawn_trigger_multiple, InitializeTriggerMultipleEntity},
    {"model", SpawnWallGibModelEntity},
    {spawn_mot_model, SpawnMiscModelEntity},
    {spawn_trigger_once, Spawn_trigger_once},
    {spawn_trigger_relay, Spawn_trigger_relay},
    {spawn_trigger_hurt, SpawnTriggerHurtEntity},
    {spawn_trigger_delay, SpawnTriggerDelayEntity},
    {spawn_target_portal, Spawn_target_portal},
    {spawn_func_portal, SpawnMiscPortalEntity},
    {spawn_client_effect, SpawnMiscEffectorEntity},
    {spawn_map_effect, SpawnMapEffectEntity},
    {spawn_map_effect, SpawnMapEffectEntity},
    {0, 0}
};
}

char* IdealStringPool::InternStringAndDecodeNewlines(char* text) {
    int length = strlen(text) + 1;
    char* result = (char*)SizeBufferFindCString(&g_entityStrings, text);
    if (result)
        return result;
    if (g_serverState == 1) {
        result = g_serverServices.ResolveEntityModelOrInlineName(text);
        if (result)
            return result;
        for (SpawnEntry* entry = g_spawnTable; entry->name; ++entry) {
            if (text[0] == entry->name[0] && text[1] == entry->name[1] && !strcmp(text, entry->name))
                return entry->name;
        }
    }
    result = (char*)SizeBufferGetSpace(&g_entityStrings, length);
    char* out = result;
    // The loop includes the NUL. A final backslash consumes that byte.
    for (int i = 0; i < length; ++i) {
        if (text[i] == '\\' && i < length - 1) {
            if (text[++i] == 'n')
                *out++ = '\n';
            else
                *out++ = '\\';
        } else {
            *out++ = text[i];
        }
    }
    return result;
}

// The BSP model at CWorldCollision + 0xb4 supplies the cluster mask.
struct SoundVisibilityModel {
    virtual void Slot00(); virtual void Slot04(); virtual void Slot08(); virtual void Slot0c();
    virtual void Slot10(); virtual void Slot14(); virtual void Slot18(); virtual void Slot1c();
    virtual void Slot20(); virtual void Slot24(); virtual void Slot28(); virtual void Slot2c();
    virtual void Slot30(); virtual void Slot34(); virtual void Slot38(); virtual void Slot3c();
    virtual void Slot40(); virtual void Slot44(); virtual void Slot48(); virtual void Slot4c();
    virtual void Slot50(); virtual void Slot54(); virtual void Slot58(); virtual void Slot5c();
    virtual void Slot60(); virtual void Slot64(); virtual void Slot68(); virtual void Slot6c();
    virtual void Slot70();
    virtual unsigned char* ClusterMask(int cluster);
};

int IdealStringPool::ServerBroadcastSoundMessage(char* sample, int channel, unsigned flags,
        CEntity* ent, float* origin, float* direction, float* extra, int attenuation, int volume) {
    if (g_pClient_weapon_predict_ps)
        return 1;
    if (g_serverState != 2)
        return 0;
    int sound = g_serverServices.ServerFindOrPrecacheSoundIndex(sample);
    if (ent)
        flags |= 0x80;
    unsigned char* mask = 0;
    if (g_worldCollision.bsp && (flags & 1) && (flags & 0x80) && !(flags & 0x10)) {
        int cluster = g_worldCollision.WorldGetLeafCluster(g_worldCollision.WorldFindPointLeaf(ent->origin));
        mask = ((SoundVisibilityModel*)g_worldCollision.bsp)->ClusterMask(cluster);
    }
    int i;
    CClient* client;
    for (i = 0, client = g_pServer_clients; i < g_nServer_max_clients; ++i, ++client) {
        if (!client->state || !client->active)
            continue;
        ShineSizeBuffer* msg = &client->connection->channel.outgoing;
        if ((flags & 1) && (flags & 0x80) && !(flags & 0x10)) {
            CEntity* listener = g_ppServer_entities[client->playerState->clientEntityIndex];
            if (listener != ent) {
                if (!mask)
                    continue;
                int n = g_worldCollision.WorldGetLeafCluster(g_worldCollision.WorldFindPointLeaf(listener->origin));
                if (!(mask[n >> 3] & (1 << (n & 7))))
                    continue;
            }
        }
        g_networkMessages.NetworkMessageWriteByte(msg, 11);
        g_networkMessages.NetworkMessageWriteByte(msg, flags);
        g_networkMessages.NetworkMessageWrite16Bits(msg, sound);
        if (flags & 0x80)
            g_networkMessages.NetworkMessageWrite16Bits(msg, ent->number);
        int j;
        if (flags & 1)
            for (j = 0; j < 3; ++j)
                g_networkMessages.NetworkMessageWriteScaledFloatAs24Bits(msg, origin[j]);
        if (flags & 2)
            for (j = 0; j < 3; ++j)
                g_networkMessages.NetworkMessageWriteScaledFloatAs24Bits(msg, direction[j]);
        if (flags & 4)
            for (j = 0; j < 3; ++j)
                g_networkMessages.NetworkMessageWriteScaledFloatAs16Bits(msg, extra[j]);
        if (flags & 8)
            g_networkMessages.NetworkMessageWriteByte(msg, channel);
        if (flags & 0x20)
            g_networkMessages.NetworkMessageWriteByte(msg, volume);
        if (flags & 0x40)
            g_networkMessages.NetworkMessageWriteByte(msg, attenuation);
    }
    return 1;
}

int IdealStringPool::ServerQueueClientOpcode13String(CClient* client, char* text, unsigned flags, int extra) {
    if (g_serverState != 2)
        return 0;
    ShineSizeBuffer* msg = &client->connection->channel.queuedReliable;
    g_networkMessages.NetworkMessageWriteByte(msg, 13);
    g_networkMessages.NetworkMessageWriteByte(msg, flags);
    g_networkMessages.NetworkMessageWriteString(msg, text);
    if (flags & 0x20)
        g_networkMessages.NetworkMessageWriteByte(msg, extra);
    return 1;
}

int IdealStringPool::EntityLoadAndSpawnMapEntities(char* cursor) {
    g_nMax_server_entities = 1024;
    g_nNum_server_entities = g_nServer_max_clients + 1;
    ServerMapParser* parser = new ServerMapParser;
    CEntity* ent = 0;
    while (cursor) {
        parser->Reset();
        cursor = parser->ParseBlock(cursor);
        if (!parser->className[0])
            continue;
        int index = !ent ? 0 : g_serverServices.ServerAllocateObjectIndex();
        CEntity*& slot = g_ppServer_entities[index];
        slot = g_serverServices.ServerCreateAndLinkObjectByClassName(parser->className);
        if (!g_ppServer_entities[index]) {
            g_freeEntitySlots[--g_freeSlotCursor] = index;
            continue;
        }
        ent = g_ppServer_entities[index];
        ent->uniqueId = g_nextUniqueId;
        ++g_nextUniqueId;
        ent->number = index;
        ((MapEntity*)g_ppServer_entities[index])->ApplyMapKeyValuePairs(parser);
        if (g_nMax_server_entities <= 0)
            g_pEngineHost->ErrorFormatted("OBJ_NUM: bad number %i", 0);
        if (ent != g_ppServer_entities[0] && g_serverServices.GameRulesGetCurrentType() == 2 &&
            (ent->spawnFlags & 0x800))
            ent->ServerDestroyIndexedObject();
        else
            ent->OnSpawn();
    }
    delete parser;
    return 0;
}

void ServerMovement::EntitySanitizeOriginAndClampVelocity(CEntity* ent) {
    for (int i = 0; i < 3; ++i) {
        if ((*(unsigned*)&ent->velocity[i] & g_dwFloat_nan_exponent_mask) == g_dwFloat_nan_exponent_mask) {
            g_pEngineHost->PrintFormatted(5, "Got a NaN velocity on %s\n", ent->className);
            ent->velocity[i] = 0;
        }
        if ((*(unsigned*)&ent->origin[i] & g_dwFloat_nan_exponent_mask) == g_dwFloat_nan_exponent_mask) {
            g_pEngineHost->PrintFormatted(5, "Got a NaN origin on %s\n", ent->className);
            ent->origin[i] = 0;
        }
        float limit = g_cvar_sv_maxvelocity.numericValue;
        if (g_cvar_sv_maxvelocity.numericValue < ent->velocity[i])
            ent->velocity[i] = limit;
        else {
            float minimum = -g_cvar_sv_maxvelocity.numericValue;
            if (minimum > ent->velocity[i])
                ent->velocity[i] = minimum;
        }
    }
}

int ServerMovement::EntityRunScheduledThinkIfDue(CEntity* ent) {
    float time = ent->nextThinkTime;
    if (time <= 0 || time > g_flServer_game_time + 0.001)
        return 1;
    ent->nextThinkTime = 0;
    ent->OnThink();
    return !ent->removedOrInvalid;
}

void ServerMovement::EntityDispatchCollisionTouchCallbacks(CEntity* ent, ServerTraceResult* trace, int) {
    if (g_nLevel_freeze_players)
        return;
    CEntity* other = (CEntity*)trace->hitObject;
    if (other->removedOrInvalid)
        return;
    if (other->solidType || other->clipMask)
        other->OnTouch(ent, (ShineCollisionPlane*)&trace->plane, trace->surface);
    if (ent->removedOrInvalid || other->removedOrInvalid)
        return;
    if (ent->solidType || ent->clipMask)
        ent->OnTouch(other, (ShineCollisionPlane*)&trace->plane, trace->surface);
}

void ServerMovement::EntityMoveClientLinked(CEntity* ent) {
    if (g_pfnClient_init_callback)
        g_pfnClient_init_callback(ent);
    EntitySanitizeOriginAndClampVelocity(ent);
    if (!EntityRunScheduledThinkIfDue(ent))
        return;
    if (ent->entityType == 41)
        ((LinkedClientEntity*)ent)->UpdateLinkedClient();
    ent->LinkToWorld();
    if (g_pfnClient_end_server_frame)
        g_pfnClient_end_server_frame(ent);
    EntityMoveAttachedChildren(ent, g_vectorOrigin, g_vectorOrigin);
}

void ServerMovement::ApplyEntityVerticalGravityStep(CEntity* ent, float scale) {
    ent->velocity[2] -= g_cvar_sv_gravity.numericValue * scale * g_dEngine_frame_delta_sec;
}

void ServerMovement::ApplyEntityVerticalBuoyancyStep(CEntity* ent, float scale) {
    if (scale < 0)
        scale = 0;
    else if (scale > 1)
        scale = 1;
    ent->velocity[2] += g_cvar_sv_gravity.numericValue * scale * g_dEngine_frame_delta_sec;
}

// These expressions preserve the component order and aliasing of the vector macros.
#define Copy3(a,b) ((b)[0]=(a)[0], (b)[1]=(a)[1], (b)[2]=(a)[2])
#define Add3(a,b,c) ((c)[0]=(a)[0]+(b)[0], (c)[1]=(a)[1]+(b)[1], (c)[2]=(a)[2]+(b)[2])
#define Sub3(a,b,c) ((c)[0]=(a)[0]-(b)[0], (c)[1]=(a)[1]-(b)[1], (c)[2]=(a)[2]-(b)[2])
static inline void Scale3(const float* a, float s, float* b) {
    b[0] = a[0] * s; b[1] = a[1] * s; b[2] = a[2] * s;
}
static inline void Advance3(float* a, float s, const float* b) {
    a[0] += s * b[0]; a[1] += s * b[1]; a[2] += s * b[2];
}
#define Dot3(a,b) ((a)[0]*(b)[0]+(a)[1]*(b)[1]+(a)[2]*(b)[2])
#define Moving(e) ((e)->velocity[0] || (e)->velocity[1] || (e)->velocity[2] || \
                   (e)->angularVelocity[0] || (e)->angularVelocity[1] || (e)->angularVelocity[2])

ServerTraceResult ServerMovement::EntityTraceMoveAndDispatchTouches(CEntity* ent, float* move) {
    Vector3 start, end;
    ServerTraceResult trace;
    Copy3(ent->origin, start);
    Add3(start, move, end);
retry:
    unsigned mask = ent->clipMask ? ent->clipMask : 0x103;
    trace = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(start, ent->mins, ent->maxs, end, ent, mask, 0);
    Copy3(trace.endPosition, ent->origin);
    ent->LinkToWorld();
    if (trace.startSolid || trace.fraction != 1.0) {
        EntityDispatchCollisionTouchCallbacks(ent, &trace, -1);
        if (ent->removedOrInvalid)
            return trace;
        if (((CEntity*)trace.hitObject)->removedOrInvalid) {
            Copy3(start, ent->origin);
            ent->LinkToWorld();
            goto retry;
        }
    }
    if (!ent->removedOrInvalid)
        TriggerEntityAreaTouches(ent);
    return trace;
}

void ServerMovement::EntityMovePusherChain(CEntity* ent) {
    if (ent->flags & 0x1000)
        return;
    g_pPushed_stack_top = g_aPushed_entities;
    CEntity* part;
    for (part = ent; part; part = part->team) {
        Copy3(part->origin, part->savedOrigin);
        Copy3(part->angles, part->savedAngles);
    }
    Vector3 move, rotation;
    for (part = ent; part; part = part->team) {
        if (Moving(ent)) {
            Scale3(ent->velocity, g_dEngine_frame_delta_sec, move);
            Scale3(ent->angularVelocity, g_dEngine_frame_delta_sec, rotation);
            if (!EntityTryPushMoveWithRollback(part, move, rotation))
                break;
        }
    }
    if (!part && Moving(ent))
        EntityMoveAttachedChildren(ent, move, rotation);
    if (g_pPushed_stack_top > &g_aPushed_entities[1024])
        g_pEngineHost->ErrorFormatted("pushed_p > &pushed[MAX_COBJECTS], memory corrupted");
    if (part) {
        for (part = ent; part; part = part->team) {
            Copy3(part->savedOrigin, part->origin);
            Copy3(part->savedAngles, part->angles);
            // VC6 reads the think time after restoring both vectors.
            if (((volatile CEntity*)part)->nextThinkTime > 0)
                part->nextThinkTime += 0.1;
            part->InvokeBlocked(g_pPush_blocker);
        }
    } else {
        for (part = ent; part; part = part->team)
            EntityRunScheduledThinkIfDue(part);
    }
}

void ServerMovement::EntityMoveThinkOnly(CEntity* ent) {
    EntityRunScheduledThinkIfDue(ent);
}

void ServerMovement::EntityMoveIntegrateWithoutCollision(CEntity* ent) {
    Advance3(ent->angles, g_dEngine_frame_delta_sec, ent->angularVelocity);
    NormalizeThreeAngles(ent->angles);
    Advance3(ent->origin, g_dEngine_frame_delta_sec, ent->velocity);
    if (EntityRunScheduledThinkIfDue(ent))
        g_sServerCollisionWorld.ServerWorldLinkObject(ent);
}

void ServerMovement::EntityUpdateWaterContentsAndTransitionSound(CEntity* ent) {
    unsigned wasInWater = ent->waterContents & 0x38;
    ent->waterContents = g_sServerCollisionWorld.ServerWorldPointContents(ent->origin);
    unsigned inWater = ent->waterContents & 0x38;
    if (inWater)
        ent->inWater = 1;
    else
        ent->inWater = 0;
    if (!wasInWater && inWater)
        g_serverServices.PlaySound(ent, 0, "misc/h2ohit1.wav", 255, 1.0f);
    else if (wasInWater && !inWater)
        g_serverServices.PlaySound(ent, 0, "misc/h2ohit1.wav", 255, 1.0f);
}

int ServerMovement::EntityTryPushMoveWithRollback(CEntity* pusher, float* move, float* rotation) {
    Vector3 mins, maxs, forward, right, up, relative, rotated, delta;
    int i;
    for (i = 0; i < 3; ++i) {
        mins[i] = pusher->absMin[i] + move[i];
        maxs[i] = pusher->absMax[i] + move[i];
    }
    Sub3(g_vectorOrigin, rotation, relative);
    AnglesToForwardRightUpVectors(relative, forward, right, up);
    g_pPushed_stack_top->entity = pusher;
    Copy3(pusher->origin, g_pPushed_stack_top->origin);
    Copy3(pusher->angles, g_pPushed_stack_top->angles);
    if (pusher->client)
        g_pPushed_stack_top->yaw = pusher->playerState->deltaAngles[1];
    ++g_pPushed_stack_top;
    Add3(pusher->origin, move, pusher->origin);
    Add3(pusher->angles, rotation, pusher->angles);
    NormalizeThreeAngles(pusher->angles);
    pusher->LinkToWorld();

    CEntity* ent;
    for (i = 1, ent = g_ppServer_entities[i]; i < g_nNum_server_entities; ++i, ent = g_ppServer_entities[i]) {
        if (!ent || ent->removedOrInvalid)
            continue;
        if (ent->movementType == 7 || ent->movementType == 12 || !ent->movementType || ent->movementType == 8)
            continue;
        if (ent->client && !ent->solidType)
            continue;
        if (ent->groundEntity != pusher) {
            if (ent->absMin[0] >= maxs[0] || ent->absMax[0] <= mins[0] ||
                ent->absMin[1] >= maxs[1] || ent->absMax[1] <= mins[1] ||
                ent->absMin[2] >= maxs[2] || ent->absMax[2] <= mins[2])
                continue;
            if (!g_sServerCollisionWorld.CheckEntityStuckInWorld(ent))
                continue;
        }
        if (pusher->movementType != 7 && ent->groundEntity != pusher)
            goto blocked;
        g_pPushed_stack_top->entity = ent;
        Copy3(ent->origin, g_pPushed_stack_top->origin);
        Copy3(ent->angles, g_pPushed_stack_top->angles);
        ++g_pPushed_stack_top;
        Add3(ent->origin, move, ent->origin);
        if (ent->playerState)
            ent->playerState->deltaAngles[1] += rotation[1];
        Sub3(ent->origin, pusher->origin, relative);
        rotated[0] = Dot3(relative, forward);
        rotated[1] = -Dot3(relative, right);
        rotated[2] = Dot3(relative, up);
        Sub3(rotated, relative, delta);
        Add3(ent->origin, delta, ent->origin);
        if (ent->groundEntity != pusher)
            ent->groundEntity = 0;
        if (!g_sServerCollisionWorld.CheckEntityStuckInWorld(ent)) {
            ent->LinkToWorld();
            continue;
        }
        Sub3(ent->origin, move, ent->origin);
        if (g_sServerCollisionWorld.CheckEntityStuckInWorld(ent))
            goto blocked;
        --g_pPushed_stack_top;
    }
    // The stack is shared across the full pusher chain, including attached children.
    PushedState* saved;
    for (saved = g_pPushed_stack_top - 1; saved >= g_aPushed_entities; --saved)
        TriggerEntityAreaTouches(saved->entity);
    return 1;
blocked:
    g_pPush_blocker = ent;
    for (saved = g_pPushed_stack_top - 1; saved >= g_aPushed_entities; --saved) {
        Copy3(saved->origin, saved->entity->origin);
        Copy3(saved->angles, saved->entity->angles);
        if (saved->entity->client)
            saved->entity->playerState->deltaAngles[1] = saved->yaw;
        saved->entity->LinkToWorld();
    }
    return 0;
}

struct MovementClipper {
    void ClipVelocityVector(float*, float*, float*, float);
};
extern MovementClipper g_movementClipper;
struct TrajectoryEvaluator {
    void Evaluate(int*, float, float*);
    void EvaluateDelta(int*, float, float*);
};
extern TrajectoryEvaluator g_trajectoryEvaluator;
struct TrajectoryEntity : CEntity {
    void SetOriginAndResetTrajectory(float*);
};

static inline float Length3(const float* v) {
    return (float)sqrt(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]);
}

static inline void MultiplyAdd(const float* a, float scale, const float* b, float* out) {
    out[0] = a[0] + scale * b[0];
    out[1] = a[1] + scale * b[1];
    out[2] = a[2] + scale * b[2];
}

void __cdecl EntityMoveTrajectoryWithCollision(CEntity* ent) {
    Vector3 end, velocity, otherVelocity;
    ServerTraceResult trace;
    if (ent->flags & 0x2000000) {
        Copy3(ent->velocity, ent->positionDelta);
        Copy3(ent->origin, ent->netOrigin);
        ent->positionTime = ent->lastTeleportTime;
    } else {
        Copy3(ent->positionDelta, ent->velocity);
        ent->velocity[2] += (g_flServer_game_time - ent->positionTime) * ent->positionGravity;
    }
    ent->flags &= ~0x2000000;
    g_trajectoryEvaluator.Evaluate(&ent->physicsMode, g_flServer_game_time, end);
    Advance3(ent->angles, g_dEngine_frame_delta_sec, ent->angularVelocity);
    for (int i = 0; i < 3; ++i)
        ent->angles[i] = UnpackAngle16BitToDegrees(ent->angles[i]);
    trace = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(ent->origin, ent->mins, ent->maxs,
                                                                end, ent->owner, ent->clipMask, 0);
    Copy3(trace.endPosition, ent->origin);
    ent->LinkToWorld();
    if (trace.fraction != 1) {
        if (trace.surface->flags & 4) {
            ent->removedOrInvalid = 1;
            return;
        }
        if (ent->movementType == 10) {
            float time = g_flServer_prev_game_time + (g_flServer_game_time - g_flServer_prev_game_time) * trace.fraction;
            g_trajectoryEvaluator.EvaluateDelta(&ent->physicsMode, time, velocity);
            Copy3(((CEntity*)trace.hitObject)->velocity, otherVelocity);
            Sub3(velocity, otherVelocity, velocity);
            MultiplyAdd(velocity, -2 * Dot3(velocity, trace.plane.normal), trace.plane.normal, ent->positionDelta);
            Add3(ent->positionDelta, otherVelocity, ent->positionDelta);
            if (ent->flags & 0x800000) {
                Scale3(ent->positionDelta, 0.65f, ent->positionDelta);
                if (trace.plane.normal[2] > 0.2 && Length3(ent->positionDelta) < 40) {
                    ((TrajectoryEntity*)ent)->SetOriginAndResetTrajectory(trace.endPosition);
                    ent->movementType = 0;
                    ent->rotationType = 0;
                    ent->serverFlags = 0;
                    return;
                }
            }
            Add3(ent->origin, trace.plane.normal, ent->origin);
            Copy3(ent->origin, ent->netOrigin);
            ent->positionTime = g_flServer_game_time;
        }
        g_serverMovement.EntityDispatchCollisionTouchCallbacks(ent, &trace, -1);
    }
    g_serverMovement.EntityRunScheduledThinkIfDue(ent);
}

void ServerMovement::EntityMoveWithGravityAndCollision(CEntity* ent) {
    if (ent->physicsMode == 6) {
        EntityMoveTrajectoryWithCollision(ent);
        if (!ent->removedOrInvalid)
            TriggerEntityAreaTouches(ent);
        return;
    }
    if (!EntityRunScheduledThinkIfDue(ent) || (ent->flags & 0x200))
        return;
    EntitySanitizeOriginAndClampVelocity(ent);
    Vector3 oldVelocity, average, move;
    Copy3(ent->velocity, oldVelocity);
    if (ent->movementType != 5 && ent->movementType != 9 && ent->movementType != 11 &&
        ent->movementType != 25 && !(ent->flags & 0x200))
        ApplyEntityVerticalGravityStep(ent, 1);
    Advance3(ent->angles, g_dEngine_frame_delta_sec, ent->angularVelocity);
    for (int i = 0; i < 3; ++i)
        ent->angles[i] = UnpackAngle16BitToDegrees(ent->angles[i]);
    Add3(oldVelocity, ent->velocity, average);
    Scale3(average, 0.5f, average);
    float dt = (float)g_dEngine_frame_delta_sec;
    Scale3(average, dt, move);
    ServerTraceResult trace;
    trace = EntityTraceMoveAndDispatchTouches(ent, move);
    if (trace.fraction == 1 || ent->removedOrInvalid)
        return;
    if (trace.fraction == 0) {
        Scale3(oldVelocity, g_dEngine_frame_delta_sec, move);
        trace = EntityTraceMoveAndDispatchTouches(ent, move);
        if (trace.fraction == 1 || ent->removedOrInvalid)
            return;
    }
    float bounce;
    if (ent->movementType == 10)
        bounce = 1.5f;
    else if (ent->movementType == 11)
        bounce = 2;
    else
        bounce = 1;
    Copy3(((CEntity*)trace.hitObject)->velocity, oldVelocity);
    Sub3(ent->velocity, oldVelocity, ent->velocity);
    g_movementClipper.ClipVelocityVector(ent->velocity, trace.plane.normal, ent->velocity, bounce);
    Add3(ent->velocity, oldVelocity, ent->velocity);
    if (trace.plane.normal[2] > 0.7 && ent->movementType != 11 && ent->movementType != 25 &&
        (ent->velocity[2] < 60 || ent->movementType != 10)) {
        if (trace.plane.normal[2] != 1.0) {
            float* normal = trace.plane.normal;
            if (((ent->velocity[0] * normal[0] + ent->velocity[1] * normal[1]) +
                    ent->velocity[2] * normal[2]) / normal[2] < 60) {
                ent->groundEntity = (CEntity*)trace.hitObject;
                ent->flags |= 0x200;
                Copy3(g_vectorOrigin, ent->velocity);
                Copy3(g_vectorOrigin, ent->angularVelocity);
            }
        } else {
            ent->flags |= 0x200;
            ent->groundEntity = (CEntity*)trace.hitObject;
            Copy3(g_vectorOrigin, ent->velocity);
            Copy3(g_vectorOrigin, ent->angularVelocity);
        }
    }
    EntityDispatchCollisionTouchCallbacks(ent, &trace, -1);
    EntityUpdateWaterContentsAndTransitionSound(ent);
}

// Type 1 shares the link and its preceding type word with CEntity, but its
// vectors are at different displacements from the link.
struct AttachedPoint {
    float cargoOrigin[3], cargoAngles[3], angles[3];
    int type;
    ShineIntrusiveLink link;
    unsigned char fields30[0x38 - 8];
    float origin[3];
};

bool ServerMovement::EntityMoveAttachedChildren(CEntity* ent, float* move, float* rotation) {
    if (!ent->hasAttachedChildren)
        return true;
    Vector3 angles, relative, delta, origin, rotated, offset, forward, right, up;
    Add3(ent->angles, rotation, angles);
    relative[0] = -angles[0];
    relative[1] = -angles[1];
    relative[2] = -angles[2];
    NormalizeThreeAngles(angles);
    NormalizeThreeAngles(relative);
    AnglesToForwardRightUpVectors(relative, forward, right, up);
    ShineIntrusiveLink* head = &ent->children;
    Copy3(ent->origin, origin);
    ShineIntrusiveLink* link = head->next;
    while (link != &ent->children) {
        AttachedPoint* point = (AttachedPoint*)((char*)link - (int)&((AttachedPoint*)0)->link);
        switch (point->type) {
        case 0: {
            CEntity* child = (CEntity*)((char*)link - (int)&((CEntity*)0)->attachment);
            Sub3(child->cargoOrigin, g_vectorOrigin, relative);
            rotated[0] = Dot3(relative, forward);
            rotated[1] = -Dot3(relative, right);
            rotated[2] = Dot3(relative, up);
            Sub3(rotated, g_vectorOrigin, delta);
            Sub3(child->origin, origin, offset);
            Sub3(delta, offset, delta);
            Sub3(angles, child->cargoAngles, child->angles);
            NormalizeThreeAngles(child->angles);
            if (!EntityTryPushMoveWithRollback(child, delta, rotation))
                return false;
            if (child->hasAttachedChildren && !EntityMoveAttachedChildren(child, move, rotation))
                return false;
            break;
        }
        case 1:
            Sub3(point->cargoOrigin, g_vectorOrigin, relative);
            rotated[0] = Dot3(relative, forward);
            rotated[1] = -Dot3(relative, right);
            rotated[2] = Dot3(relative, up);
            Sub3(rotated, g_vectorOrigin, delta);
            Sub3(point->origin, origin, offset);
            Sub3(delta, offset, delta);
            Sub3(angles, point->cargoAngles, point->angles);
            NormalizeThreeAngles(point->angles);
            Add3(point->origin, delta, point->origin);
            break;
        }
        link = link->next;
        if (link == head)
            break;
    }
    return true;
}

struct PhysicsMover : CSMovedObject {
    void ClearEntityPhysicsVector4CC();
    void ServerPhysicsIntegrateVelocityAndDamping(float);
    void ComputeRotatedEntityVectorsAndAngles(void*, Vector3*, Vector3*, float*, float*, float);
    void ComputeRotatedBasisAndWrapAngles(void*, float*, float*, float*, float*, float, int);
    void ServerObjectBakeRotationIntoBaseAngles();
    void ServerObjectUpdateAnglesFromAxisRotation();
};

void ServerMovement::EntityMovePhysicsIterative(CSMovedObject* ent) {
    PhysicsMover* mover = (PhysicsMover*)ent;
    mover->ClearEntityPhysicsVector4CC();
    EntityApplyScaledGravityToPhysicsVelocity(ent, 1);
    bool blocked = false;
    mover->ServerPhysicsIntegrateVelocityAndDamping((float)g_dEngine_frame_delta_sec);
    g_pPushed_stack_top = g_aPushed_entities;
    Vector3 average, move, rotation;
    int i;
    for (i = 0; i < 3; ++i)
        average[i] = (ent->previousVelocity[i] + ent->velocity[i]) * 0.5;
    if (average[0] || average[1] || average[2] || Moving(ent) || ent->rotationSpeed) {
        Copy3(ent->previousVelocity, ent->velocity);
        float elapsed = 0;
        int steps = 0;
        while (steps < 15 && elapsed < 1) {
            ++steps;
            float left = 1 - elapsed;
            mover->ServerPhysicsIntegrateVelocityAndDamping((float)(left * g_dEngine_frame_delta_sec));
            for (i = 0; i < 3; ++i)
                average[i] = (ent->previousVelocity[i] + ent->velocity[i]) * 0.5;
            Scale3(average, g_dEngine_frame_delta_sec, move);
            Scale3(move, left, move);
            Scale3(ent->angularVelocity, g_dEngine_frame_delta_sec, rotation);
            Scale3(rotation, left, rotation);
            float angle = (float)((ent->rotationSpeed * g_dEngine_frame_delta_sec) * left);
            float fraction = EntityStepPushAndRotatePhysics(ent, move, rotation, angle,
                                                            (float)(left * g_dEngine_frame_delta_sec));
            elapsed += fraction * left;
            if (!fraction)
                blocked = true;
        }
        if (!elapsed)
            blocked = true;
    }
    if (!blocked && Moving(ent))
        EntityMoveAttachedChildren(ent, move, rotation);
    if (g_pPushed_stack_top > &g_aPushed_entities[1024])
        g_pEngineHost->ErrorFormatted("pushed_p > &pushed[MAX_COBJECTS], memory corrupted");
    if (blocked) {
        // Each iteration delays the original mover by another tenth of a second.
        for (CEntity* part = ent; part; part = part->team)
            if (ent->nextThinkTime > 0)
                ent->nextThinkTime += 0.1;
        ent->InvokeBlocked(g_pPush_blocker);
    }
    EntityRunScheduledThinkIfDue(ent);
}

struct MovementSphere {
    Vector3 center;
    unsigned fields[2];
    float radius;
};

typedef char CheckMovementSphere[sizeof(MovementSphere) == 24 ? 1 : -1];

float WrapAngle360(float);

static inline double VectorLengthDouble(const float* v) {
    return sqrt(Dot3(v, v));
}

static inline void Cross3(const float* a, const float* b, float* out) {
    out[0] = a[1] * b[2] - a[2] * b[1];
    out[1] = a[2] * b[0] - a[0] * b[2];
    out[2] = a[0] * b[1] - a[1] * b[0];
}

static inline void SwapVectors(float* a, float* b) {
    for (int i = 0; i < 3; ++i) {
        float temp = a[i];
        a[i] = b[i];
        b[i] = temp;
    }
}

static inline float NormalizeTo(const float* in, float* out) {
    float length = (float)sqrt(Dot3(in, in));
    if (!length) {
        out[0] = out[1] = out[2] = 0;
        return 0;
    }
    float inverse = 1.0 / length;
    Scale3(in, inverse, out);
    return length;
}

static inline void NormalizeAxis(float* axis) {
    float length = (float)sqrt(Dot3(axis, axis));
    if (length) {
        float inverse = 1.0f / length;
        Scale3(axis, inverse, axis);
    }
}

float ServerMovement::EntityStepPushAndRotatePhysics(CSMovedObject* ent, float* move,
        float* rotation, float angle, float dt) {
    PhysicsMover* mover = (PhysicsMover*)ent;
    ServerTraceResult traces[64];
    Vector3 unblockedDisplacement[64], ends[64], starts[64], contacts[64];
    unsigned mask = ent->clipMask;
    if (!mask)
        mask = 0x103;
    int i;
    for (i = 0; i < 3; ++i) {
        double units = move[i] * 8.0;
        move[i] = (int)(units > 0.0 ? units + 0.5 : units - 0.5) * 0.125;
    }
    if (!ent->collisionSpheres)
        return 1;
    int count = 0;
    mover->ComputeRotatedEntityVectorsAndAngles(ent->collisionSpheres, starts, ends, move, rotation, angle);
    float fraction = 1;
    MovementSphere* sphere;
    int componentOffset = 0;
    // Trace each swept sphere up to the zero-radius sentinel.
    for (sphere = (MovementSphere*)ent->collisionSpheres; sphere->radius;
            ++sphere, componentOffset += 3, ++count) {
        traces[count] = g_sServerCollisionWorld.ServerTraceSphereWorldAndObjects(
            (float*)starts + componentOffset, sphere->radius, (float*)ends + componentOffset, ent, mask);
        if (traces[count].fraction <= fraction && traces[count].fraction < 1.0) {
            fraction = traces[count].fraction;
            Vector3 step, turn, start, end;
            Scale3(move, fraction, step);
            Scale3(rotation, fraction, turn);
            mover->ComputeRotatedBasisAndWrapAngles(ent->collisionSpheres, start, end, step, turn,
                                                    angle * fraction, count);
            if (g_sServerCollisionWorld.ServerTraceSphereStartSolidWorldObject(ent, end,
                    ((MovementSphere*)ent->collisionSpheres)[count].radius)) {
                ServerTraceResult retry = g_sServerCollisionWorld.ServerTraceSphereWorldAndObjects(
                    start, sphere->radius, end, ent, mask);
                float partial = retry.fraction * fraction;
                Scale3(move, partial, step);
                Scale3(rotation, partial, turn);
                mover->ComputeRotatedBasisAndWrapAngles(ent->collisionSpheres, start, end, step, turn,
                                                        angle * partial, count);
                if (g_sServerCollisionWorld.ServerTraceSphereStartSolidWorldObject(ent, end,
                        ((MovementSphere*)ent->collisionSpheres)[count].radius))
                    partial *= partial / fraction;
                retry.fraction = partial;
                traces[count] = retry;
                fraction = traces[count].fraction;
            }
        }
    }
    Vector3 savedOrigin, savedAngles;
    Copy3(ent->origin, savedOrigin);
    Copy3(ent->angles, savedAngles);
    float savedAngle = ent->rotationAngle;
    Scale3(move, fraction, move);
    angle *= fraction;
    // Recheck the shortened move against every sphere.
    if (fraction < 1.0) {
        for (i = 0; i < count; ++i) {
            Vector3 from, to;
            mover->ComputeRotatedBasisAndWrapAngles(ent->collisionSpheres, from, to, move, rotation, angle, i);
            if (g_sServerCollisionWorld.ServerTraceSphereStartSolidWorldObject(ent, to,
                    ((MovementSphere*)ent->collisionSpheres)[i].radius)) {
                ServerTraceResult hit = g_sServerCollisionWorld.ServerTraceSphereWorldAndObjects(
                    from, ((MovementSphere*)ent->collisionSpheres)[i].radius, to, ent, mask);
                if (hit.allSolid || hit.startSolid)
                    hit.fraction = 0;
                traces[i] = hit;
                traces[i].fraction = fraction *= hit.fraction;
                Scale3(move, hit.fraction, move);
                Scale3(rotation, hit.fraction, rotation);
                angle *= hit.fraction;
            }
        }
    }
    Add3(ent->origin, move, ent->origin);
    ent->rotationAngle += angle;
    ent->rotationAngle = WrapAngle360(ent->rotationAngle);
    ent->LinkToWorld();
    mover->ServerObjectUpdateAnglesFromAxisRotation();
    if (fraction < 1.0) {
        Copy3(ent->previousVelocity, ent->velocity);
        mover->ServerPhysicsIntegrateVelocityAndDamping(fraction * dt);
        Vector3 origin;
        Copy3(ent->origin, origin);
        // Recompute the contact positions from the pre-move transform.
        SwapVectors(ent->origin, savedOrigin);
        SwapVectors(ent->angles, savedAngles);
        float newAngle = ent->rotationAngle;
        ent->rotationAngle = savedAngle;
        mover->ComputeRotatedEntityVectorsAndAngles(ent->collisionSpheres, starts, contacts, move, rotation, angle);
        SwapVectors(ent->origin, savedOrigin);
        SwapVectors(ent->angles, savedAngles);
        ent->rotationAngle = newAngle;
        // The DLL leaves this vector uninitialized when fraction <= 0.05.
        Vector3 velocity;
        for (i = 0; i < count; ++i) {
            if (traces[i].fraction <= fraction) {
                if (fraction > 0.05) {
                    Vector3 before, after;
                    Sub3(contacts[i], starts[i], before);
                    Scale3(before, (1 - fraction) / ((fraction + 0.001) * (dt + 0.001)), before);
                    Sub3(ends[i], contacts[i], after);
                    Scale3(after, fraction / ((1 - fraction + 0.001) * (dt + 0.001)), after);
                    Add3(before, after, velocity);
                }
                float radius = Length3(((MovementSphere*)ent->collisionSpheres)[i].center);
                Vector3 offset, radial, direction, reflected, bounce, impulse, unitImpulse;
                Sub3(traces[i].endPosition, origin, offset);
                if (!offset[0] && !offset[1] && !offset[2])
                    Copy3(ent->velocity, offset);
                if (Dot3(velocity, traces[i].plane.normal) > 0)
                    continue;
                NormalizeTo(offset, radial);
                float speed = NormalizeTo(velocity, direction);
                g_movementClipper.ClipVelocityVector(direction, traces[i].plane.normal, reflected, 2);
                Scale3(reflected, speed, bounce);
                Scale3(bounce, 0.9f, bounce);
                Sub3(bounce, velocity, impulse);
                float magnitude = NormalizeTo(impulse, unitImpulse);
                Vector3 linear, tangent, lever, spin;
                float projection = -Dot3(unitImpulse, radial);
                Scale3(radial, -projection, linear);
                Scale3(linear, magnitude, linear);
                Add3(ent->velocity, linear, ent->velocity);
                Sub3(impulse, linear, tangent);
                Sub3(contacts[i], origin, lever);
                float distance = VectorLengthDouble(lever);
                double arm = distance;
                float translation = 24.0 / (arm + 24.0);
                float angular = arm / (arm + 24.0);
                Scale3(tangent, translation, linear);
                Add3(ent->velocity, linear, ent->velocity);
                Scale3(tangent, angular, spin);
                if (radius > 0.1) {
                    mover->ServerObjectBakeRotationIntoBaseAngles();
                    Vector3 axis, component, projected;
                    Cross3(radial, spin, axis);
                    NormalizeAxis(axis);
                    // The grouping below affects rounding on the x87.
                    float rate = (float)sqrt(spin[1] * spin[1] + spin[2] * spin[2] + spin[0] * spin[0])
                        * 180.0f / (distance * 3.14159265358979323846f);
                    Scale3(axis, rate, component);
                    float dot = axis[0] * ent->rotationAxis[0] +
                        (axis[1] * ent->rotationAxis[1] + axis[2] * ent->rotationAxis[2]);
                    Scale3(axis, dot, projected);
                    Sub3(ent->rotationAxis, projected, ent->rotationAxis);
                    Add3(ent->rotationAxis, component, ent->rotationAxis);
                    ent->rotationSpeed = VectorLengthDouble(ent->rotationAxis);
                    Copy3(ent->angles, ent->baseAngles);
                }
                EntityDispatchCollisionTouchCallbacks(ent, &traces[i], -1);
            } else {
                Sub3(starts[i], contacts[i], unblockedDisplacement[i]);
            }
        }
    }
    return fraction;
}
