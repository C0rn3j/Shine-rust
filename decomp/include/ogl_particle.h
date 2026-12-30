#ifndef SHINE_DECOMP_OGL_PARTICLE_H
#define SHINE_DECOMP_OGL_PARTICLE_H

#include "ogl_shader_eval.h"

struct OGLParticle {
    OGLParticle *previous, *next;
    float origin[3];
    OGLVec3 history[8];
    float position[3], velocity[3], movement_axis[3];
    int life_remaining, life_initial;
    float color[4], previous_color[4], color_delta[4];
    int pool_index;
    float size, size_delta;
};
typedef char CheckParticle[sizeof(OGLParticle) == 220 ? 1 : -1];

struct OGLParticleMovementStage {
    int kind;
    OGLEffectorWaveform waveform;
};
typedef char CheckMovementStage[sizeof(OGLParticleMovementStage) == 28 ? 1 : -1];

struct OGLParticleMotionConfig {
    float yaw, yaw_variation, pitch, pitch_variation, speed, speed_variation;
    int lifetime, lifetime_variation;
    float color[4], color_variation[4], target[4], target_variation[4];
    float velocity_increment[3];
    int mode;
    uint flags;
    OGLParticleMovementStage movement[4];
    int movement_count;
    float axis[3], axis_variation[3];
    float size, size_variation, target_size, target_size_variation, segment_offset;
    int segment_max, stack_size;
    float life_position_scale;
};
typedef char CheckMotionConfig[sizeof(OGLParticleMotionConfig) == 288 ? 1 : -1];

// Both paths at 0x2002ccdf..0x2002ccf8 pass a pool selector as argument
// three. The motion routine uses only the particle and configuration.
extern "C" void __cdecl AdvanceParticleMotion(OGLParticle*, OGLParticleMotionConfig*, int);

// The clone copies exactly 0xa6 DWORDs, ending just before the pool pointers.
struct OGLParticleSprayData {
    OGLParticleMotionConfig primary;
    float position[3], position_variation[3];
    OGLParticle* head;
    int capacity, secondary_capacity, active, secondary_active;
    int emits, variation, collision_mode;
    float plane_axis[3], plane_offset[3];
    struct Secondary : OGLParticleMotionConfig { Secondary(); } secondary;
    int secondary_multiplier;
    float duration;
};
typedef char CheckParticleSprayData[sizeof(OGLParticleSprayData) == 664 ? 1 : -1];

struct OGLParticleSpray : OGLClientEffect {
    OGLParticleSprayData data;
    OGLParticle *free_head, *secondary_free_head, *pool, *secondary_pool;
    int last_frame;
    static void* operator new(uint size);
    OGLParticleSpray(const OGLParticleSpray&);
    virtual ~OGLParticleSpray();
    virtual void Slot04();
    virtual int Slot0c(uint);
    virtual OGLClientEffect* CloneRenderElementBase();
    virtual int UpdateStages(OGLEffector*, OGLSceneRenderEntry*, float);
    virtual int ParseParameters(OGLEffector*, char*);
    int InitializeParticleSprayPools();
    int UpdateParticleSprayOncePerFrame(OGLParticleSprayData*);
    int UpdateParticleAndHandleCollision(OGLParticle*, OGLParticleSprayData*);
    int SpawnParticleFromPool(OGLParticleSprayData*, OGLParticleMotionConfig*);
    int ParseParticleWaveMovement(OGLEffector*, OGLParticleMovementStage*, char*);
    int ParseParticleWhirlMovement(OGLEffector*, OGLParticleMovementStage*, char*);
    int ParseParticleSqueezeMovement(OGLEffector*, OGLParticleMovementStage*, char*);
    int ParseParticleMovementStage(OGLEffector*, OGLParticleMovementStage*, OGLParticleMotionConfig*, char*);
    void ParseParticleStageParameters(OGLEffector*, OGLParticleMotionConfig*, char*);
    void ParseParticleCollisionParameters(OGLEffector*, OGLParticleSprayData*, char*, char*);
};
typedef char CheckSpraySize[sizeof(OGLParticleSpray) == 708 ? 1 : -1];

#endif
