#include "ogl_particle.h"
#include "ogl_color.h"

OGLParticleSprayData::Secondary::Secondary() {}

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
    *(OGLColorRGBA*)stage.color = OGLColorRGBA(.6f, .6f, .8f, 1);
    *(OGLColorRGBA*)stage.color_variation = OGLColorRGBA(.1f, .1f, .1f, .1f);
    *(OGLColorRGBA*)stage.target = OGLColorRGBA(0, 0, .8f, .1f);
    *(OGLColorRGBA*)stage.target_variation = OGLColorRGBA(.1f, .1f, .2f, .1f);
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
