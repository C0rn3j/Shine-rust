#ifndef SHINE_DECOMP_OGL_PARTICLE_BEAM_H
#define SHINE_DECOMP_OGL_PARTICLE_BEAM_H

#include "ogl_particle.h"
#include "ogl_lightmap.h"

extern "C" {
extern OGLSceneRenderEntry* g_pCurrent_render_entity;
void __cdecl AnglesToDirectionVectors(float*, float*, float*, float*);
}

static __forceinline void CopyParticleVector(float* dest, const float* src) {
    dest[0] = src[0];
    dest[1] = src[1];
    dest[2] = src[2];
}

// Both spawn and motion use the frame basis to offset the target. Each
// scaled vector is temporary; the three calls reuse one stack slot.
static __forceinline void SetBeamEndpoint(OGLParticle* p) {
    OGLVec3 target, forward, right, up;
    {
        OGLVec3 angles;
        CopyParticleVector(&angles.flX, g_OGLRenderFrameInput.angles);
        AnglesToDirectionVectors(&angles.flX, &forward.flX, &right.flX, &up.flX);
    }
    OGLVec3 origin;
    CopyParticleVector(&origin.flX, g_pCurrent_render_entity->beam_target->origin);
    {
        OGLVec3 delta;
        delta.SetThreeWordComponents(forward.flX * 5, forward.flY * 5, forward.flZ * 5);
        // These references preserve VC6's Y/Z load order in the next addition.
        float& y = target.flY;
        float& z = target.flZ;
        target.flX = origin.flX + delta.flX;
        y = origin.flY + delta.flY;
        z = origin.flZ + delta.flZ;
    }
    {
        OGLVec3 delta;
        delta.SetThreeWordComponents(right.flX * 2, right.flY * 2, right.flZ * 2);
        target.flX += delta.flX;
        target.flY += delta.flY;
        target.flZ += delta.flZ;
    }
    {
        OGLVec3 delta;
        delta.SetThreeWordComponents(up.flX * 4, up.flY * 4, up.flZ * 4);
        target.flX -= delta.flX;
        target.flY -= delta.flY;
        target.flZ -= delta.flZ;
    }
    CopyParticleVector(&p->history[0].flX, &target.flX);
}

#endif
