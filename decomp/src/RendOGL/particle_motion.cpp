#include "ogl_particle_beam.h"
#include "ogl_color.h"

extern "C" {
void __cdecl ApplyParticleMovementStages(OGLParticle*, OGLParticleMotionConfig*);

void __cdecl AdvanceParticleMotion(OGLParticle* p, OGLParticleMotionConfig* config, int) {
    if (config->mode != 4) {
        // The shift counts down through zero. History[-1] aliases the origin.
        if (config->stack_size != 1)
            for (int i = config->stack_size - 1; i >= 0; --i)
                CopyParticleVector(&p->history[i].flX, &p->history[i - 1].flX);
        CopyParticleVector(&p->history[0].flX, p->position);
        OGLVec3 sum;
        sum.SetThreeWordComponents(p->origin[0] + p->velocity[0],
                                   p->origin[1] + p->velocity[1],
                                   p->origin[2] + p->velocity[2]);
        CopyParticleVector(p->origin, &sum.flX);
        CopyParticleVector(p->position, p->origin);
    } else if (g_pCurrent_render_entity->beam_target) {
        SetBeamEndpoint(p);
    }
    if (config->movement_count) ApplyParticleMovementStages(p, config);
    if (config->life_position_scale != 0) {
        float scale = (float)p->life_remaining / p->life_initial * config->life_position_scale;
        p->position[0] *= scale;
        p->position[1] *= scale;
    }
    {
        OGLVec3 velocity;
        velocity.SetThreeWordComponents(config->velocity_increment[0] + p->velocity[0],
                                        config->velocity_increment[1] + p->velocity[1],
                                        config->velocity_increment[2] + p->velocity[2]);
        p->velocity[0] = velocity.flX;
        p->velocity[1] = velocity.flY;
        p->velocity[2] = velocity.flZ;
    }
#pragma inline_depth(0)
    *(OGLColorRGBA*)p->previous_color = *(OGLColorRGBA*)p->color;
    *(OGLColorRGBA*)p->color += *(OGLColorRGBA*)p->color_delta;
    --p->life_remaining;
    p->size += p->size_delta;
}
}
