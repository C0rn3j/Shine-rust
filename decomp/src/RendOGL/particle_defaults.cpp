#include "ogl_types.h"

struct OGLParticleMotionConfig {
    float yaw, yaw_variation, pitch, pitch_variation, speed, speed_variation;
    int lifetime, lifetime_variation;
    float color[4], color_variation[4], target[4], target_variation[4];
    float velocity_increment[3];
    uchar pad_6c[0xb4];
};

struct OGLParticleSprayData {
    OGLParticleMotionConfig primary;
    float position[3], position_variation[3];
    struct OGLParticle* head;
    int capacity, secondary_capacity, active, secondary_active;
    int emits, variation, collision_mode;
    float plane_axis[3], plane_offset[3];
    OGLParticleMotionConfig secondary;
    int secondary_multiplier;
    float duration;
    uchar tail[20];
};
typedef char CheckParticleSprayData[sizeof(OGLParticleSprayData) == 684 ? 1 : -1];

extern "C" {
int __stdcall InitializeParticleStageDefaults(OGLParticleSprayData* data) {
    OGLParticleMotionConfig& stage = data->primary;
    data->variation = 15;
    data->collision_mode = 0;
    stage.yaw = 0;
    stage.yaw_variation = 360;
    stage.pitch = 90;
    stage.pitch_variation = 40;
    stage.speed = .05f;
    stage.speed_variation = .01f;
    data->capacity = 4096;
    data->secondary_capacity = 0;
    data->active = data->secondary_active = 0;
    data->emits = 100;
    stage.lifetime = 60;
    stage.lifetime_variation = 15;
    stage.color[0] = .6f;
    stage.color[1] = .6f;
    stage.color[2] = .8f;
    stage.color[3] = 1;
    stage.color_variation[0] = .1f;
    stage.color_variation[1] = .1f;
    stage.color_variation[2] = .1f;
    stage.color_variation[3] = .1f;
    stage.target[0] = 0;
    stage.target[1] = 0;
    stage.target[2] = .8f;
    stage.target[3] = .1f;
    stage.target_variation[0] = .1f;
    stage.target_variation[1] = .1f;
    stage.target_variation[2] = .2f;
    stage.target_variation[3] = .1f;
    stage.velocity_increment[0] = 0;
    stage.velocity_increment[1] = 0;
    stage.velocity_increment[2] = -.001f;
    data->duration = 0;
    return 1;
}

int __stdcall InitializeParticleSprayDefaults(OGLParticleSprayData* data) {
    InitializeParticleStageDefaults(data);
    data->head = 0;
    return 1;
}
}
