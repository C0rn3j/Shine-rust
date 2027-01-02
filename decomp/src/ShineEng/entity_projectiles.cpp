// The powerup teardown jumps straight to the item base destructor.
struct __declspec(novtable) CSPowerupItemObject;
#include "factories/server_objects.h"
#include "ideal_event_types.h"
#include "entity_client.h"
#include "server_movement.h"
#include "startup.h"
#include "world_events.h"
#include "server_services.h"
#include "entity_geometry.h"
#include "entity_motion_flags.h"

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

CSBaseSellObject::CSBaseSellObject() { reflectionCount = 0; }
CSBaseSellObject::~CSBaseSellObject() {}
CSBlasterSellObject::CSBlasterSellObject() {}
CSBlasterSellObject::~CSBlasterSellObject() {}
CSSSonicSellObject::CSSSonicSellObject() {}
CSSSonicSellObject::~CSSSonicSellObject() {}
CSMissileObject::CSMissileObject() {}
CSMissileObject::~CSMissileObject() {}
CSGrenadeObject::CSGrenadeObject() {}
CSGrenadeObject::~CSGrenadeObject() {}
int CSBaseSellObject::GetClassSize() { return sizeof(*this); }
int CSGrenadeObject::GetClassSize() { return sizeof(*this); }

void CSBaseSellObject::OnSpawn() {
    mass = 0.01f;
    movementType = 5;
    Copy3(velocity, angles);
    VectorToEulerAngles(angles, angles);
    angles[1] += 180;
    if (angles[1] > 360)
        angles[1] -= 360;
    Normalize3(velocity);
    Scale3(velocity, speed, velocity);
    Zero3(force);
    Zero3(torque);
    flags |= 0x4000;
    solidType = 6;
    ServerObjectSetModelByName("bomb.smd");
    mins[0] = mins[1] = mins[2] = -8;
    maxs[0] = maxs[1] = maxs[2] = 8;
    LinkToWorld();
    linearDampingMode = 0;
    angularDampingMode = 0;
}
void CSBaseSellObject::OnTouch(CEntity*, ShineCollisionPlane*, ShineCollisionSurface*) {
    Detonate();
    removedOrInvalid = 1;
}
void CSBlasterSellObject::OnSpawn() {
    movementType = 9;
    clipMask = 0x2030103;
    className = "Blaster_Sell";
    VectorToPitchYawAngles(velocity, angles);
    Normalize3(velocity);
    Scale3(velocity, g_cvar_w_blaster_speed.numericValue, velocity);
    Round3(origin);
    weapon = 6;
    physicsMode = 3;
    rotationTime = g_flServer_game_time;
    Copy3(origin, netOrigin);
    Copy3(velocity, positionDelta);
    positionTime = g_flServer_game_time;
    serverFlags |= 8;
    solidType = 2;
    float half = g_cvar_w_missile_size.numericValue * 0.5;
    mins[0] = mins[1] = mins[2] = -half;
    maxs[0] = maxs[1] = maxs[2] = half;
    nextThinkTime = g_flServer_game_time + 60.0;
    LinkToWorld();
    linearDampingMode = 0;
    angularDampingMode = 0;
}
void CSSSonicSellObject::OnSpawn() {
    movementType = 9;
    clipMask = 0x2030103;
    className = "SSonic_Sell";
    VectorToPitchYawAngles(velocity, angles);
    Normalize3(velocity);
    Scale3(velocity, g_cvar_w_ssonic_speed.numericValue, velocity);
    Round3(velocity);
    Round3(origin);
    weapon = 8;
    physicsMode = 3;
    rotationTime = g_flServer_game_time;
    clefIndex = g_serverServices.ServerFindPrecachedEffectorIndex("SonicProjectile");
    Copy3(origin, netOrigin);
    Copy3(velocity, positionDelta);
    positionTime = g_flServer_game_time;
    serverFlags |= 8;
    solidType = 2;
    float half = g_cvar_w_missile_size.numericValue * 0.5;
    mins[0] = mins[1] = mins[2] = -half;
    maxs[0] = maxs[1] = maxs[2] = half;
    nextThinkTime = g_flServer_game_time + 60.0;
    LinkToWorld();
    linearDampingMode = 0;
    angularDampingMode = 0;
}
void CSMissileObject::OnSpawn() {
    movementType = 9;
    clipMask = 0x2030103;
    className = "missile";
    VectorToPitchYawAngles(velocity, angles);
    Normalize3(velocity);
    Scale3(velocity, g_cvar_w_missile_speed.numericValue, velocity);
    weapon = 5;
    physicsMode = 3;
    Round3(origin);
    Round3(angles);
    Copy3(origin, netOrigin);
    Copy3(velocity, positionDelta);
    positionTime = g_flServer_game_time;
    serverFlags |= 8;
    flags |= 0x4000;
    solidType = 2;
    float half = g_cvar_w_missile_size.numericValue * 0.5;
    mins[0] = mins[1] = mins[2] = -half;
    maxs[0] = maxs[1] = maxs[2] = half;
    nextThinkTime = g_flServer_game_time + 0.1;
    spawnTime = g_flServer_game_time;
    LinkToWorld();
    linearDampingMode = 0;
    angularDampingMode = 0;
    ServerCreatePositionalSoundEvent(-1, "weapon/rl/rl_3.wav", origin, 0);
}
void CSGrenadeObject::OnSpawn() {
    spawnTime = g_flServer_game_time;
    movementType = 10;
    clipMask = 0x2030103;
    className = "grenade";
    VectorToPitchYawAngles(velocity, angles);
    float forward[3], up[3];
    AnglesToForwardRightUpVectors(angles, forward, 0, up);
    Scale3(forward, g_cvar_w_grenade_speed.numericValue, velocity);
    AddScaled3(velocity, 100, up);
    angularVelocity[0] = 0;
    angularVelocity[1] = 0;
    angularVelocity[2] = 300;
    weapon = 3;
    Round3(origin);
    Round3(angles);
    physicsMode = 6;
    Copy3(origin, netOrigin);
    Copy3(velocity, positionDelta);
    positionTime = g_flServer_game_time;
    positionGravity = Value(g_cvar_sv_gravity);
    serverFlags |= 0x18;
    rotationType = 3;
    Copy3(angles, netAngles);
    Copy3(angularVelocity, netAngularVelocity);
    rotationTime = g_flServer_game_time;
    flags |= 0x804000;
    solidType = 2;
    float half = g_cvar_w_grenade_size.numericValue * 0.5;
    mins[0] = mins[1] = mins[2] = -half;
    maxs[0] = maxs[1] = maxs[2] = half;
    nextThinkTime = g_flServer_game_time + 0.1;
    state = 0;
    LinkToWorld();
    impactNormalIndex = -1;
    linearDampingMode = 0;
    angularDampingMode = 0;
}
void CSBlasterSellObject::OnThink() { Detonate(); }
void CSMissileObject::OnThink() {
    if (spawnTime + 60 < g_flServer_game_time) {
        Detonate();
        return;
    }
    nextThinkTime = g_flServer_game_time + 0.1;
    QueueEvent(
        &g_Ideal_ai_event_heap, AI_EVT_MISSILE_ENGINE, IdealEvent::EngineMissile, 0.15f, 1, 0, 0, 512, 128);
}
void CSGrenadeObject::OnThink() {
    if (spawnTime + g_cvar_w_grenade_delay.numericValue < g_flServer_game_time) {
        Detonate();
        return;
    }
    nextThinkTime = g_flServer_game_time + 0.1;
    QueueEvent(
        &g_Ideal_ai_event_heap, AI_EVT_MISSILE_ENGINE, IdealEvent::EngineGrenade, 0.15f, 1, 0, 0, 512, 64);
}
static inline void ProjectileImpact(CEntity* self, CEntity* other, NetworkCvar& setting) {
    if (other->solidType == 4 && other->takeDamage && other->health > 0) {
        float delta[3];
        Sub3(other->origin, self->origin, delta);
        float amount = setting.numericValue;
        ApplyEntityDamageAndKnockback(other, self, self->owner, delta, self->owner->origin,
                                     g_vectorOrigin, amount, (int)amount, 1, 0, 0, -2);
    }
}
void CSBlasterSellObject::OnTouch(CEntity* other, ShineCollisionPlane* plane, ShineCollisionSurface* surface) {
    if (surface && (surface->flags & 4)) {
        solidType = 0;
        removedOrInvalid = 1;
        return;
    }
    if (other->entityType == 15)
        return;
    impactNormalIndex = plane->directionIndex;
    Detonate();
    ProjectileImpact(this, other, g_cvar_w_hyperblaster_damage);
}
void CSMissileObject::OnTouch(CEntity* other, ShineCollisionPlane* plane, ShineCollisionSurface* surface) {
    if (surface && (surface->flags & 4)) {
        solidType = 0;
        removedOrInvalid = 1;
        return;
    }
    impactNormalIndex = plane->directionIndex;
    Detonate();
    ProjectileImpact(this, other, g_cvar_w_missile_damage);
}
void CSGrenadeObject::OnTouch(CEntity* other, ShineCollisionPlane* plane, ShineCollisionSurface* surface) {
    if (surface && (surface->flags & 4) && plane->normal[2] != -1.0) {
        removedOrInvalid = 1;
        return;
    }
    impactNormalIndex = plane->directionIndex;
    if (other->takeDamage == 2) {
        Detonate();
        return;
    }
    float spin = Length3(velocity) * 2 + 300;
    if (spin > 1500) spin = 1500;
    ServerObjectRandomizeAngularVelocity(spin);
    Round3(angles);
    Round3(angularVelocity);
    Copy3(angles, netAngles);
    Copy3(angularVelocity, netAngularVelocity);
    rotationTime = g_flServer_game_time;
    if (rand() & 1)
        ServerCreatePositionalSoundEvent(-1, "weapon/gl/hgrenb1a.wav", origin, 0);
    else
        ServerCreatePositionalSoundEvent(-1, "weapon/gl/hgrenb2a.wav", origin, 0);
    if (plane->normal[2] > 0.8)
        QueueEvent(
            &g_Ideal_ai_event_heap, AI_EVT_SOUND_LANDING, IdealEvent::LandingGrenadeFloor, 0.1f, 1, 0, 0, 512, 512);
    else if (plane->normal[2] < -0.8)
        QueueEvent(
            &g_Ideal_ai_event_heap, AI_EVT_SOUND_LANDING, IdealEvent::LandingGrenadeCeiling, 0.1f, 1, 0, 0, 512, 512);
    else
        QueueEvent(
            &g_Ideal_ai_event_heap, AI_EVT_SOUND_LANDING, IdealEvent::LandingGrenadeWall, 0.1f, 1, 0, 0, 512, 512);
}
void CSBlasterSellObject::Detonate() {
    ValidateOwner(this);
    ApplyRadiusDamageToEntities(this, owner, Value(g_cvar_w_hyperblaster_damage), 0, 20, 9);
    ServerSpawnTemporaryEventWithParameter(40, origin, impactNormalIndex);
    removedOrInvalid = 1;
}
void CSSSonicSellObject::Detonate() {
    ValidateOwner(this);
    CEntity* volume = g_server.ServerAllocateIndexedObjectByType(34, 0, 0);
    Copy3(origin, volume->origin);
    volume->owner = owner;
    volume->OnSpawn();
    removedOrInvalid = 1;
}
void CSGrenadeObject::Detonate() {
    ValidateOwner(this);
    ApplyRadiusDamageToEntities(this, owner, Value(g_cvar_w_grenade_damage), 0,
                                Value(g_cvar_w_grenade_damage_radius), 6);
    IdealEventRecord* event = QueueEvent(
        &g_Ideal_ai_event_heap, AI_EVT_EXPLOSION, IdealEvent::ExplosionGrenade, 0.15f, 1, 0, 0, 1024, 256);
    if (event) event->SetSource(owner);
    solidType = 0;
    removedOrInvalid = 1;
    ServerSpawnTemporaryEventWithParameter(34, origin, impactNormalIndex);
}
void CSMissileObject::Detonate() {
    ValidateOwner(this);
    IdealEventRecord* event = QueueEvent(
        &g_Ideal_ai_event_heap, AI_EVT_EXPLOSION, IdealEvent::ExplosionRocket, 0.15f, 1, 0, 0, 1024, 256);
    if (event) event->SetSource(owner);
    ApplyRadiusDamageToEntities(this, owner, Value(g_cvar_w_missile_damage), 0,
                                Value(g_cvar_w_missile_damage_radius), 8);
    removedOrInvalid = 1;
    float normal[3], point[3];
    LookupByteNormalVector(impactNormalIndex, normal);
    point[0] = origin[0] + 8 * normal[0];
    point[1] = origin[1] + 8 * normal[1];
    point[2] = origin[2] + 8 * normal[2];
    ServerSpawnTemporaryEventWithParameter(35, point, impactNormalIndex);
}

void CSBuhhObject::ConfigureBuhhPolyAnim(int, int, float amount, char** list, float* point,
                                         float* offset, int index) {
    if (offset) {
        float delta[3];
        Copy3(offset, delta);
        Add3(point, delta, origin);
    } else
        Copy3(point, origin);
    int count = 0;
    while (list[count]) ++count;
    if (index < 0) {
        if (count) count = rand() % count;
    } else
        count = index > count ? 0 : index;
    if (amount > 0) damage = amount;
    else damage = 0;
    className = "polyanim";
    clefName = list[count];
}
void CSVolumeBuhhObject::RunBuhhEffect() {
    ValidateOwner(this);
    g_nMeans_of_death = 11;
    traceLength = effectiveRadius * 4;
    VolumeBuhhTraceRadialSamples(traces, traceLength);
    VolumeBuhhScaleFromRadialTraces(traces);
    VolumeBuhhBuildTraceContributions(traces, reflections);
    VolumeBuhhApplyDamageToObjects();
    if (g_cvar_w_volume_buhh_write_debud_tga.GetInteger())
        VolumeBuhhWriteDebugSliceImage(reflections);
}
void CSVolumeBuhhObject::OnThink() {
    if (!stage) {
        RunBuhhEffect();
        startTime = g_flServer_game_time;
        stage = 1;
        nextThinkTime = g_flServer_game_time + 0.1;
        return;
    }
    switch (stage) {
    case 1:
        g_idealFallbackPool.ServerBroadcastSoundMessage("weapon/supersonic/expl.wav", 0, 1, this,
                                                        origin, 0, 0, 0, 0);
        stage = 2;
        VolumeBuhhApplyNearbyImpulse();
        ServerObjectAddNetworkEvent(73, 0);
        break;
    case 2:
        stage = 3;
        break;
    case 3: {
        VolumeBuhhUpdateObjectForces();
        float age = g_flServer_game_time - startTime;
        if (age > Value(g_cvar_w_sonic_life_time))
            stage = 4;
        break;
    }
    case 4:
        removedOrInvalid = 1;
        break;
    }
    nextThinkTime = g_flServer_game_time + 0.1;
}
void CSVolumeBuhhObject::VolumeBuhhTraceRadialSamples(ServerTraceResult* rays, float length) {
    float low[3] = {-1,-1,-1}, high[3] = {1,1,1};
    for (int i = 0; i < 26; i++) {
        float* dir = g_afSonicProbeDirections[i];
        float distance = Length3(dir);
        if (!distance) distance = 1;
        float end[3];
        Scale3(dir, length / distance, end);
        Add3(origin, end, end);
        rays[i] = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(origin, low, high, end, 0, 0x103, 0);
    }
}
void CSVolumeBuhhObject::VolumeBuhhBuildTraceContributions(ServerTraceResult* rays, VolumeBuhhRayContribution* out) {
    float limit = effectiveRadius / traceLength;
    for (int i = 0; i < 26; ++i) {
        ServerTraceResult& ray = rays[i];
        VolumeBuhhRayContribution& r = out[i];
        if (ray.fraction < limit && !(ray.surface->flags & 4)) {
            r.active = 1;
            r.trace = &ray;
            float* dir = r.directionToOrigin;
            Sub3(origin, ray.endPosition, out[i].directionToOrigin);
            float distance = Length3(dir);
            if (distance > 0.1)
                Normalize3(r.directionToOrigin);
            else
                Zero3(r.directionToOrigin);
            float ratio = ray.fraction / limit;
            float weight = 1 - ratio * ratio;
            r.energy = (double)effectiveDamage * weight * (1.5 / 26);
            r.radius = 2 * baseRadius * sqrt(weight);
            r.radiusSquared = r.radius * r.radius;
        } else
            r.active = 0;
    }
}
extern "C" void __cdecl VolumeBuhhMapEffectToDebugColor(float value, float* rgb) {
    if (value <= 0) Zero3(rgb);
    Zero3(rgb);
    if (value > 1023) rgb[0] = 127;
    else if (value > 511) rgb[0] = 255 - (value - 512) * 0.25f;
    else rgb[0] = value * 0.5f;
    if (value > 400) {
        if (value > 912) rgb[1] = 255;
        else rgb[1] = (value - 400) * 0.5f;
    }
    if (value > 900) {
        if (value > 1411) rgb[2] = 255;
        else rgb[2] = (value - 900) * 0.5f;
    }
}

static inline float UnitDirection(float* delta, float* direction) {
    float length = Length3(delta);
    if (!length) {
        Zero3(direction);
        return 0;
    }
    float reciprocal = 1.0 / length;
    Scale3(delta, reciprocal, direction);
    return length;
}

void CSBoxObject::OnTouch(CEntity* other, ShineCollisionPlane* plane, ShineCollisionSurface*) {
    if (!other->groundEntity || other->groundEntity == this) return;
    float delta[3], direction[3], center[3], impulse[3];
    float oldAngles[3], newAngles[3];
    union { float amount; float adjusted[3]; };
    amount = other->mass / mass * 20 * 0.1;
    if (solidType == 4) {
        Add3(maxs, mins, center);
        Scale3(center, 0.5f, center);
        Add3(center, origin, center);
        Sub3(center, other->origin, delta);
    } else
        Sub3(origin, other->origin, delta);
    if (!plane) return;
    UnitDirection(delta, direction);
    float alignment = -Dot3(direction, plane->normal);
    if (alignment > 0) {
        alignment = 1 - alignment;
        if (alignment > 0) {
            Add3(direction, plane->normal, impulse);
            Scale3(impulse, amount, impulse);
            Scale3(impulse, alignment, impulse);
            Add3(impulse, delta, adjusted);
            VectorToPitchYawAngles(delta, oldAngles);
            VectorToPitchYawAngles(adjusted, newAngles);
            float change = newAngles[1] - oldAngles[1];
            angles[1] += WrapAngle360(change);
            angles[1] = WrapAngle360(angles[1]);
        }
    }
}

static inline bool AffectedByVolume(unsigned char movement) {
    return movement == 3 || movement == 6 || movement == 5 || movement == 10 ||
           movement == 15 || movement == 17 || movement == 18;
}
void CSVolumeBuhhObject::VolumeBuhhApplyNearbyImpulse() {
    for (int i = 1; i < g_nNum_server_entities; ++i) {
        CEntity* e = g_ppServer_entities[i];
        if (!e || e->removedOrInvalid || !(e->flags & EntityMotion::Grounded) || !AffectedByVolume(e->movementType))
            continue;
        float delta[3];
        Sub3(origin, e->origin, delta);
        float dist2 = Dot3(delta, delta);
        if (dist2 < effectiveRadiusSquared) {
            float distance = sqrt(dist2);
            float impulse = (effectiveRadiusSquared - dist2) * effectiveDamage / effectiveRadiusSquared;
            float maximum = g_cvar_w_sonicmaxquakeamplitude.GetInteger();
            if (impulse > maximum) impulse = maximum;
            float lateral = sin(distance * 6.2831855f / g_cvar_w_sonicquakewavelength.GetInteger())
                          * (g_cvar_w_sonicquake_h_waveamplitude.GetInteger() * impulse);
            e->velocity[2] += impulse;
            delta[2] = 0;
            Normalize3(delta);
            Scale3(delta, lateral, delta);
            Add3(delta, e->velocity, e->velocity);
            if (e->movementType == 6 || e->movementType == 10) {
                e->flags &= ~EntityMotion::Grounded;
                e->ServerObjectRandomizeAngularVelocity(impulse);
            } else if ((e->movementType == 3 || e->movementType == 17) &&
                       g_pServer_game_rules->settings->tactical && (e->client || e->entityType == 41))
                e->playerState->quakeKick = impulse * 8;
        }
    }
}

CSPowerupItemObject::~CSPowerupItemObject() {}

void CSVolumeBuhhObject::VolumeBuhhWriteDebugSliceImage(VolumeBuhhRayContribution* rays) {
    unsigned char* pixels = (unsigned char*)AllocateAviObject(600 * 600 * 4);
    float point[3], color[3];
    int y, x, i;
    float effect, topOffset, sideOffset;
#define SlicePixel(col, row) (pixels + ((row) * 600 + (col)) * 4)
    for (x = 0; x < 400; ++x) {
        topOffset = (x + 0.5f - 200) * 6;
        for (y = 0; y < 400; ++y) {
            point[0] = origin[0] + topOffset;
            point[1] = origin[1] + (y + 0.5f - 200) * 6;
            point[2] = origin[2];
            unsigned contents = g_sServerCollisionWorld.ServerWorldPointContents(point);
            Zero3(SlicePixel(y, x + 200));
            if (contents & 1) {
                SlicePixel(y, x + 200)[0] = 60;
                SlicePixel(y, x + 200)[1] = 110;
                SlicePixel(y, x + 200)[2] = 200;
            } else {
                effect = VolumeBuhhEvaluateEffectAtPoint(point, rays);
                VolumeBuhhMapEffectToDebugColor(effect, color);
                for (i = 0; i < 3; ++i) SlicePixel(y, x + 200)[i] = (unsigned char)color[i];
            }
        }
    }
    for (x = 0; x < 300; ++x) {
        sideOffset = (x + 0.5f - 150) * 6;
        for (y = 0; y < 200; ++y) {
            point[0] = origin[0] + sideOffset;
            point[1] = origin[1];
            point[2] = origin[2] + (0.5f - y + 100) * 6;
            unsigned contents = g_sServerCollisionWorld.ServerWorldPointContents(point);
            Zero3(SlicePixel(x, y));
            if (contents & 1) {
                SlicePixel(x, y)[0] = 20;
                SlicePixel(x, y)[1] = 100;
                SlicePixel(x, y)[2] = 230;
            } else {
                effect = VolumeBuhhEvaluateEffectAtPoint(point, rays);
                VolumeBuhhMapEffectToDebugColor(effect, color);
                for (i = 0; i < 3; ++i) SlicePixel(x, y)[i] = (unsigned char)color[i];
            }
        }
    }
    for (x = 0; x < 300; ++x) {
        sideOffset = (x + 0.5f - 150) * 6;
        for (y = 0; y < 200; ++y) {
            point[0] = origin[0];
            point[1] = origin[1] + sideOffset;
            point[2] = origin[2] + (0.5f - y + 100) * 6;
            unsigned contents = g_sServerCollisionWorld.ServerWorldPointContents(point);
            Zero3(SlicePixel(x + 300, y));
            if (contents & 1) {
                SlicePixel(x + 300, y)[0] = 80;
                SlicePixel(x + 300, y)[1] = 170;
                SlicePixel(x + 300, y)[2] = 100;
            } else {
                effect = VolumeBuhhEvaluateEffectAtPoint(point, rays);
                VolumeBuhhMapEffectToDebugColor(effect, color);
                for (i = 0; i < 3; ++i) SlicePixel(x + 300, y)[i] = (unsigned char)color[i];
            }
        }
    }
#undef SlicePixel
    char name[64], number[64];
    sprintf(name, "%d", g_volumeImageNumber);
    int padding = 4 - strlen(name);
    int start = 0;
    if (padding > 0) {
        memset(number, '0', padding);
        start = padding;
    }
    strcpy(number + start, name);
    sprintf(name, "r_%s.tga", number);
    ++g_volumeImageNumber;
    WriteTgaImageFile24(pixels, 600, 600, name);
    EngineFreeIfNonNull(pixels);
}

void CSVolumeBuhhObject::VolumeBuhhEvaluateForceAtPoint(float* point, VolumeBuhhRayContribution* rays,
                                                       float* result) {
    float low[3] = {-1,-1,-1}, high[3] = {1,1,1};
    float delta[3], direct[3], reflected[3], toOrigin[3];
    ServerTraceResult trace;
    float range = effectiveRadius;
    Sub3(origin, point, toOrigin);
    UnitDirection(toOrigin, direct);
    float distance = Length3(toOrigin);
    bool visible = false;
    Zero3(result);
    if (distance < range) {
        trace = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(origin, low, high, point, 0, 0x103, 0);
        if (trace.fraction == 1.0) {
            float strength = (1 - distance / range) * effectiveDamage * 18;
            if (Length3(toOrigin) > 128) {
                Scale3(direct, strength, delta);
                Add3(delta, result, result);
            }
            visible = true;
        }
    }
    for (int i = 0; i < 26; ++i) {
        VolumeBuhhRayContribution& r = rays[i];
        if (!r.active) continue;
        range = r.radius;
        Sub3(r.trace->endPosition, point, delta);
        distance = Length3(delta);
        if (distance < range) {
            UnitDirection(delta, reflected);
            if (!visible || reflected[0]*direct[0]+reflected[1]*direct[1]+reflected[2]*direct[2] > 0) {
                trace = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(r.trace->endPosition,
                                                       low, high, point, 0, 0x103, 0);
                if (trace.fraction == 1.0) {
                    double strength = (1 - distance / range) * r.energy * 30;
                    delta[0] = strength * reflected[0];
                    delta[1] = strength * reflected[1];
                    delta[2] = strength * reflected[2];
                    Add3(delta, result, result);
                }
            }
        }
    }
}

// VC6 emits three distinct weighting paths. Preserve their x87 operand
// precision and the lower clamp on the blocked and out-of-range paths.
#define AccumulateVisibility(totalType, visibleType, clampLow) do {              \
    if (visible && r.trace->fraction > 0) {                                     \
        weight = direct[0] * r.directionToOrigin[0] +                           \
                 direct[1] * r.directionToOrigin[1] +                           \
                 direct[2] * r.directionToOrigin[2];                            \
        if (weight > 0) {                                                       \
            weight *= weight;                                                   \
            if ((1 - weight) * farLimit < r.trace->fraction) {                  \
                totalWeight += (totalType)weight;                               \
                visibleWeight += (visibleType)weight;                           \
            } else {                                                            \
                float threshold = (totalType)weight * nearLimit;                \
                if (threshold < r.trace->fraction) {                            \
                    float scale = (r.trace->fraction - threshold) * 1.5 / threshold; \
                    if (scale > 1.0) scale = 1;                                 \
                    else if (clampLow && scale < 0) scale = 0;                  \
                    totalWeight += weight;                                      \
                    visibleWeight += weight * scale;                            \
                } else totalWeight += weight;                                   \
            }                                                                   \
        }                                                                       \
    }                                                                           \
} while (0)
float CSVolumeBuhhObject::VolumeBuhhEvaluateEffectAtPoint(float* point, VolumeBuhhRayContribution* rays) {
    float low[3] = {-1,-1,-1}, high[3] = {1,1,1};
    float delta[3], direct[3], reflected[3];
    ServerTraceResult trace;
    float range = effectiveRadius;
    float offset[3];
    Sub3(origin, point, offset);
    UnitDirection(offset, direct);
    float distance = Length3(offset);
    float directDistance = distance;
    float fraction = directDistance / (baseRadius * 4);
    float farLimit = fraction * 1.25, nearLimit = fraction * 0.75;
    float directEffect = 0, reflectedEffect = 0;
    float weight;
    bool visible = false;
    float totalWeight = 1, visibleWeight = 1;
    if (distance < range) {
        trace = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(origin, low, high, point, 0, 0x103, 0);
        if (trace.fraction == 1.0) {
            visible = true;
            directEffect = (1 - distance / range) * effectiveDamage;
        }
    }
    for (int i = 0; i < 26; ++i) {
        VolumeBuhhRayContribution& r = rays[i];
        if (!r.active) continue;
        range = r.radius;
        Sub3(r.trace->endPosition, point, delta);
        distance = Length3(delta);
        if (distance < range) {
            trace = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(r.trace->endPosition,
                                                       low, high, point, 0, 0x103, 0);
            if (trace.fraction == 1.0) {
                UnitDirection(delta, reflected);
                float dot = reflected[0] * r.trace->plane.normal[0] +
                            reflected[1] * r.trace->plane.normal[1] +
                            reflected[2] * r.trace->plane.normal[2];
                float cosine = -dot, gain = 0;
                if (cosine >= 0) {
                    gain = 1 - cosine;
                    gain *= gain;
                    gain *= gain;
                    gain *= gain;
                    gain *= 24;
                    if (gain > 16) {
                        float excess = (gain - 16) * 0.5f;
                        gain -= excess * excess * 24;
                        if (gain < 0) gain = 0;
                    }
                    float difference[3];
                    Sub3(reflected, r.trace->plane.normal, difference);
                    fraction = UnitDirection(difference, difference);
                    gain *= 1 + fraction * dot;
                }
                float effect = (1 - distance / range) * (1 + gain) * r.energy;
                if (effect > r.energy) effect = r.energy;
                reflectedEffect += effect;
                AccumulateVisibility(double, float, false);
            } else
                AccumulateVisibility(float, float, true);
        } else
            AccumulateVisibility(float, double, true);
    }
    if (visible) directEffect *= sqrt(visibleWeight / totalWeight);
    return reflectedEffect + directEffect;
}
#undef AccumulateVisibility

static inline float Cube(float t) {
    float square = t * t;
    return square * t;
}
void CSVolumeBuhhObject::VolumeBuhhApplyDamageToObjects() {
    ValidateOwner(this);
    g_nMeans_of_death = 11;
    for (int i = 1; i < g_nNum_server_entities; ++i) {
        CEntity* e = g_ppServer_entities[i];
        if (e && !e->removedOrInvalid) {
            if (e->takeDamage && e->health > 0) {
                float center[3];
                center[0] = e->mins[0];
                center[1] = e->mins[1];
                center[2] = e->mins[2];
                center[0] += e->maxs[0];
                center[1] += e->maxs[1];
                center[2] += e->maxs[2];
                center[0] = center[0] * 0.5f;
                center[1] = center[1] * 0.5f;
                center[2] = center[2] * 0.5f;
                center[0] = center[0] + e->origin[0];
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
    }
}
void CSVolumeBuhhObject::VolumeBuhhUpdateObjectForces() {
    ValidateOwner(this);
    windTimeFactor = VolumeBuhhComputeTimeFactor();
    float gamma = g_cvar_w_sonic_gamma_of_wind.GetInteger();
    if (gamma > 0.999) gamma = 0.999f;
    float damping = -log(1 - gamma);
    for (int i = 1; i < g_nNum_server_entities; ++i) {
        CEntity* e = g_ppServer_entities[i];
        if (!e || e->removedOrInvalid || !AffectedByVolume(e->movementType)) continue;
        float buoyancy = VolumeBuhhComputeDistanceTimeFactor(e->origin);
        float center[3], wind[3], direction[3], adjustment[3];
        // Keep X separate until the world-space center is complete.
        adjustment[0] = e->maxs[0] + e->mins[0];
        center[1] = e->maxs[1] + e->mins[1];
        center[2] = e->maxs[2] + e->mins[2];
        adjustment[0] *= 0.5f;
        center[1] *= 0.5f;
        center[2] *= 0.5f;
        center[0] = adjustment[0] + e->origin[0];
        center[1] += e->origin[1];
        center[2] += e->origin[2];
        VolumeBuhhEvaluateForceAtPoint(center, reflections, wind);
        if (wind[0] || wind[1] || wind[2]) {
            Scale3(wind, windTimeFactor, wind);
            float speed = UnitDirection(wind, direction);
            double maximum = g_cvar_w_sonicmaxwindspeed.GetInteger();
            if (speed > maximum) {
                speed = maximum;
                Scale3(direction, speed, wind);
            }
            float projection = direction[0] * e->velocity[0] + direction[1] * e->velocity[1] +
                               direction[2] * e->velocity[2];
            adjustment[0] = direction[0] * projection;
            adjustment[1] = direction[1] * projection;
            adjustment[2] = direction[2] * projection;
            Sub3(wind, adjustment, adjustment);
            float dt = damping * g_dEngine_frame_delta_sec;
            float cube = Cube(dt);
            float response = 1 - 1 / (1 + (dt + cube));
            if (response > 1) response = 1;
            Scale3(adjustment, response, adjustment);
            if (e->flags & EntityMotion::Grounded) {
                if (e->movementType == 17 || e->movementType == 3)
                    Scale3(adjustment, 0.5f, adjustment);
                Add3(adjustment, e->velocity, e->velocity);
                if (adjustment[2] > g_cvar_sv_gravity.GetInteger() * g_dEngine_frame_delta_sec * 0.8 &&
                    (e->movementType == 6 || e->movementType == 10)) {
                    e->flags &= ~EntityMotion::Grounded;
                    e->ServerObjectRandomizeAngularVelocity(speed * 0.3);
                }
            } else
                Add3(adjustment, e->velocity, e->velocity);
            g_serverMovement.EntitySanitizeOriginAndClampVelocity(e);
            e->flags |= EntityMotion::ExteriorGain;
        }
        g_serverMovement.ApplyEntityVerticalBuoyancyStep(e, buoyancy);
        g_serverMovement.EntitySanitizeOriginAndClampVelocity(e);
        if (e->takeDamage == 2) {
            int radius = g_cvar_w_sonicdamagecloudradius.GetInteger();
            Sub3(origin, e->origin, wind);
            float distance = Length3(wind);
            if (distance < radius) {
                float amount = g_cvar_w_soniccloudmaxdamage.GetInteger() * distance *
                               g_dEngine_frame_delta_sec / radius;
                g_nMeans_of_death = 11;
                ApplyEntityDamageAndKnockback(e, this, owner, g_vectorOrigin, origin, g_vectorOrigin,
                                             amount, (int)amount, 1, 0, 0, -2);
            }
        }
    }
}
