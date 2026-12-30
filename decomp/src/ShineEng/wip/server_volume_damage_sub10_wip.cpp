// The powerup teardown jumps straight to the item base destructor.
struct __declspec(novtable) CSPowerupItemObject;
#include "factories/server_objects.h"
#include "entity_client.h"
#include "server_movement.h"
#include "startup.h"
#include "world_events.h"
#include "server_services.h"
#include "entity_geometry.h"

extern CServer g_server;
extern float g_vectorOrigin[3];
unsigned char __fastcall HashDwordByteSum(unsigned);
void VectorToPitchYawAngles(const float*, float*);
void AnglesToForwardRightUpVectors(const float*, float*, float*, float*);
void LookupByteNormalVector(int, float*);
float WrapAngle360(float);

extern "C" {
extern float g_flServer_game_time;
extern double g_dEngine_frame_delta_sec;
extern CWorldEventHeap g_Ideal_ai_event_heap;
extern int g_nMeans_of_death, g_nNum_server_entities;
extern CEntity** g_ppServer_entities;
extern NetworkCvar g_cvar_sv_gravity, g_cvar_w_blaster_speed, g_cvar_w_hyperblaster_damage;
extern NetworkCvar g_cvar_w_grenade_damage, g_cvar_w_grenade_damage_radius, g_cvar_w_grenade_size;
extern NetworkCvar g_cvar_w_grenade_speed, g_cvar_w_grenade_delay;
extern NetworkCvar g_cvar_w_missile_damage, g_cvar_w_missile_damage_radius, g_cvar_w_missile_size;
extern NetworkCvar g_cvar_w_missile_speed, g_cvar_w_ssonic_speed;
extern NetworkCvar g_cvar_w_sonicmaxquakeamplitude, g_cvar_w_sonicquakewavelength;
extern NetworkCvar g_cvar_w_sonicquake_h_waveamplitude, g_cvar_w_sonic_gamma_of_wind;
extern NetworkCvar g_cvar_w_sonic_life_time, g_cvar_w_sonicmaxwindspeed;
extern NetworkCvar g_cvar_w_sonicdamagecloudradius, g_cvar_w_sonicmaxshockwavedamage;
extern NetworkCvar g_cvar_w_soniccloudmaxdamage, g_cvar_w_volume_buhh_write_debud_tga;
extern int g_volumeImageNumber;
void __cdecl VectorToEulerAngles(float*, float*);
CEntity* __cdecl ServerSpawnTemporaryEventWithParameter(int, float*, int);
void __cdecl ApplyRadiusDamageToEntities(CEntity*, CEntity*, float, CEntity*, float, int);
float __cdecl ApplyEntityDamageAndKnockback(CEntity*, CEntity*, CEntity*, float*, float*, float*,
                                           float, int, int, int, char, int);
__declspec(dllimport) int __cdecl rand();
double __cdecl sqrt(double);
double __cdecl sin(double);
double __cdecl log(double);
void* __cdecl AllocateAviObject(unsigned);
void __cdecl EngineFreeIfNonNull(void*);
void __cdecl WriteTgaImageFile24(const unsigned char*, int, int, const char*);
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);
unsigned __cdecl strlen(const char*);
char* __cdecl strcpy(char*, const char*);
void* __cdecl memset(void*, int, unsigned);
#pragma intrinsic(sqrt, sin, log, strlen, strcpy, memset)
}

#define Copy3(a,b) do { (b)[0]=(a)[0]; (b)[1]=(a)[1]; (b)[2]=(a)[2]; } while (0)
#define Zero3(a) ((a)[0]=(a)[1]=(a)[2]=0)
#define Sub3(a,b,c) do { (c)[0]=(a)[0]-(b)[0]; (c)[1]=(a)[1]-(b)[1]; (c)[2]=(a)[2]-(b)[2]; } while (0)
#define Add3(a,b,c) do { (c)[0]=(a)[0]+(b)[0]; (c)[1]=(a)[1]+(b)[1]; (c)[2]=(a)[2]+(b)[2]; } while (0)
static inline void Scale3(const float* v, float scale, float* out) {
    out[0] = v[0] * scale;
    out[1] = v[1] * scale;
    out[2] = v[2] * scale;
}
static inline void AddScaled3(float* v, float scale, float* offset) {
    v[0] += offset[0] * scale;
    v[1] += offset[1] * scale;
    v[2] += offset[2] * scale;
}
static inline float Value(const NetworkCvar& setting) {
    return setting.numericValue;
}
static inline float Dot3(const float* a, const float* b) {
    return a[0]*b[0] + a[1]*b[1] + a[2]*b[2];
}
static inline float Length3(const float* a) {
    return (float)sqrt(Dot3(a, a));
}
static inline void Normalize3(float* v) {
    float length = Length3(v);
    if (length)
        Scale3(v, 1.0f / length, v);
}
static inline void Round3(float* v) {
    for (int i = 0; i < 3; i++)
        if (v[i] < 0) v[i] = (int)(v[i] - 0.5f);
        else v[i] = (int)(v[i] + 0.5f);
}
static inline void ValidateOwner(CEntity* self) {
    if (self && self->owner) {
        CEntity* e = self->owner;
        unsigned key = HashDwordByteSum((unsigned)e);
        ShineIntrusiveLink* head = &g_server.objectBuckets[key];
        ShineIntrusiveLink* p = g_server.objectBuckets[key].next;
        for (; p != head; p = p->next) {
            if (e == (CEntity*)((char*)p - 4)) {
                if (e->number != -1) return;
                break;
            }
        }
        self->owner = 0;
    }
}

void CSVolumeBuhhObject::VolumeBuhhApplyDamageToObjects() {
    ValidateOwner(this);
    g_nMeans_of_death = 11;
    for (int i = 1; i < g_nNum_server_entities; ++i) {
        CEntity* e = g_ppServer_entities[i];
        if (!e || e->removedOrInvalid || !e->takeDamage || e->health <= 0)
            continue;
        float center[3];
        float x = e->mins[0];
        center[1] = e->mins[1];
        center[2] = e->mins[2];
        center[2] = center[2] + e->maxs[2];
        center[1] = center[1] + e->maxs[1];
        x = x + e->maxs[0];
        x = x * 0.5f;
        center[1] = center[1] * 0.5f;
        center[2] = center[2] * 0.5f;
        center[0] = x + e->origin[0];
        center[1] = center[1] + e->origin[1];
        center[2] = center[2] + e->origin[2];
        float amount = VolumeBuhhEvaluateEffectAtPoint(center, reflections) * 0.05;
        float maxDamage = g_cvar_w_sonicmaxshockwavedamage.GetInteger();
        if (amount > maxDamage)
            amount = maxDamage;
        g_nMeans_of_death = 11;
        ApplyEntityDamageAndKnockback(e, this, owner, g_vectorOrigin, origin, g_vectorOrigin,
                                     amount, (int)amount, 1, 0, 0, -2);
    }
}
