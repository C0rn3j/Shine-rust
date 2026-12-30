#include "ogl_particle_beam.h"
#include "ogl_color.h"

extern "C" {
extern OGLVec3 g_afParticle_collision_pos;
__declspec(dllimport) int __cdecl rand();
float __cdecl ClampFloatToRange(float value, float lo, float hi);
}

// Keep the full random expression at each use. A float-returning wrapper
// spills the intermediate products between calls to rand().
#define ParticleRandom() ((rand() - 16383) * (1.0f / 16383))

static __forceinline void RandomizeVector(float* dest, float* base, float* variation) {
    OGLVec3 offset, result;
    // VC6 evaluates these arguments right to left (Z, Y, X).
    offset.SetThreeWordComponents(ParticleRandom() * variation[0],
                                  ParticleRandom() * variation[1],
                                  ParticleRandom() * variation[2]);
    result.SetThreeWordComponents(base[0] + offset.flX, base[1] + offset.flY, base[2] + offset.flZ);
    CopyParticleVector(dest, &result.flX);
}

int OGLParticleSpray::SpawnParticleFromPool(OGLParticleSprayData* spray, OGLParticleMotionConfig* stage) {
    int index = stage == &spray->secondary;
    if (!spray) return 0;
    OGLParticle* p = (&free_head)[index];
    if (!p || (&spray->active)[index] >= (&spray->capacity)[index]) return 0;
    (&free_head)[index] = p->next;
    if (spray->head) spray->head->previous = p;
    p->pool_index = index;
    p->next = spray->head;
    p->previous = 0;
    spray->head = p;

    if (stage->mode != 4) {
        if (!index) RandomizeVector(p->origin, spray->position, spray->position_variation);
        else CopyParticleVector(p->origin, &g_afParticle_collision_pos.flX);
        CopyParticleVector(p->position, p->origin);
        for (int i = stage->stack_size; i >= 0; --i)
            CopyParticleVector(p->origin + 3*i, p->origin);
        float yaw = stage->yaw + ParticleRandom() * stage->yaw_variation;
        float pitch = stage->pitch + ParticleRandom() * stage->pitch_variation;
        OGLVec3 angles(-pitch, yaw, 0);
        AnglesToDirectionVectors(&angles.flX, p->velocity, 0, 0);
    } else {
        CopyParticleVector(p->origin, g_pCurrent_render_entity->origin);
        CopyParticleVector(p->position, p->origin);
        if (!g_pCurrent_render_entity->beam_target)
            CopyParticleVector(&p->history[0].flX, g_pCurrent_render_entity->old_origin);
        else SetBeamEndpoint(p);
        // Beam spawn leaves the pool record's previous velocity in place.
    }
    RandomizeVector(p->movement_axis, stage->axis, stage->axis_variation);
    float speed = stage->speed + ParticleRandom() * stage->speed_variation;
    p->velocity[0] *= speed;
    p->velocity[1] *= speed;
    p->velocity[2] *= speed;

    OGLColorRGBA& color = *(OGLColorRGBA*)p->color;
    {
        float* v = stage->color_variation;
#pragma inline_depth(0)
        OGLColorRGBA delta(ParticleRandom()*v[0], ParticleRandom()*v[1],
                           ParticleRandom()*v[2], ParticleRandom()*v[3]);
        OGLColorRGBA initial(stage->color[0] + delta.r, stage->color[1] + delta.g,
                             stage->color[2] + delta.b, stage->color[3] + delta.a);
        color.r = initial.r;
        color.g = initial.g;
        color.b = initial.b;
        color.a = initial.a;
    }
    color.r = ClampFloatToRange(color.r, 0, 1);
    color.g = ClampFloatToRange(color.g, 0, 1);
    color.b = ClampFloatToRange(color.b, 0, 1);
    color.a = ClampFloatToRange(color.a, 0, 1);
    OGLColorRGBA target;
    float* v = stage->target_variation;
    OGLColorRGBA delta(ParticleRandom()*v[0], ParticleRandom()*v[1],
                       ParticleRandom()*v[2], ParticleRandom()*v[3]);
    target = *(OGLColorRGBA*)stage->target + delta;
    target.Clamp(0, 1);
    p->life_initial = p->life_remaining = stage->lifetime + (int)(ParticleRandom() * stage->lifetime_variation);
    *(OGLColorRGBA*)p->color_delta = (target - color) / (float)p->life_remaining;
    p->size = stage->size + ParticleRandom() * stage->size_variation;
    float target_size = stage->target_size + ParticleRandom() * stage->target_size_variation;
    p->size_delta = (target_size - p->size) / p->life_remaining;
    ++(&spray->active)[index];
    return 1;
}
