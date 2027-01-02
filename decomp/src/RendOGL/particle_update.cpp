#include "ogl_particle.h"
#include "ogl_scene_counters.h"
#include "ogl_lightmap.h"
#include "ogl_cvars.h"

extern "C" {
extern OGLSceneRenderEntry* g_pCurrent_render_entity;
extern int g_nRender_frame_counter;
__declspec(dllimport) int __cdecl rand();
float __cdecl EvaluateEffectorWaveformAtGlobalTime(OGLEffectorWaveform*);
float __cdecl EvaluateEffectorWaveformAtInput(OGLEffectorWaveform*, float);
void __cdecl RotateVectorAroundAxis(float*, float*, float*, float);

void __cdecl ApplyParticleMovementStages(OGLParticle* particle, OGLParticleMotionConfig* config) {
    for (int i = 0; i < config->movement_count; ++i) {
        OGLParticleMovementStage& move = config->movement[i];
        switch (move.kind) {
        case 0: {
            float scale = EvaluateEffectorWaveformAtGlobalTime(&move.waveform);
            float delta[3];
            delta[0] = particle->movement_axis[0] * scale;
            delta[1] = particle->movement_axis[1] * scale;
            delta[2] = particle->movement_axis[2] * scale;
            particle->position[0] += delta[0];
            particle->position[1] += delta[1];
            particle->position[2] += delta[2];
            break;
        }
        case 1: {
            float angle = EvaluateEffectorWaveformAtGlobalTime(&move.waveform);
            OGLVec3 rotated;
            RotateVectorAroundAxis(&rotated.flX, particle->movement_axis, particle->position, angle);
            *(OGLVec3*)particle->position = rotated;
            break;
        }
        case 2: {
            float fraction = (float)particle->life_remaining / particle->life_initial;
            float scale = EvaluateEffectorWaveformAtInput(&move.waveform, fraction);
            float z = particle->position[2];
            // Squeeze writes all three components, then restores the original Z.
            float* pos = particle->position;
            pos[0] *= scale;
            pos[1] *= scale;
            pos[2] *= scale;
            particle->position[2] = z;
            break;
        }
        }
    }
}
}

int OGLParticleSpray::UpdateParticleSprayOncePerFrame(OGLParticleSprayData* spray) {
    if (last_frame == g_nRender_frame_counter) return 1;
    last_frame = g_nRender_frame_counter;
    if (spray) {
        for (OGLParticle* p = spray->head; p;) {
            OGLParticle* next = p->next;
            UpdateParticleAndHandleCollision(p, spray);
            p = next;
        }
        int sample = rand();
        int count = spray->emits + (int)(spray->variation * ((sample - 16383) * (1.0f / 16383)));
        if (spray->duration < 0) {
            int& emitted = g_pCurrent_render_entity->particle_emit_count;
            int previous = emitted;
            int total = previous + count;
            int limit = spray->capacity;
            if (total < limit)
                emitted = total;
            else {
                count = limit - previous;
                emitted = limit;
            }
        }
        if (count > 0) {
            for (int i = 0; i < count; ++i)
                SpawnParticleFromPool(spray, &spray->primary);
        }
        return 1;
    }
    return 0;
}

static __forceinline void AddParticlePoint(float* point, float* mins, float* maxs) {
    for (int i = 0; i < 3; ++i) {
        float c = point[i];
        if (c < mins[i]) mins[i] = c;
        if (c > maxs[i]) maxs[i] = c;
    }
}

int OGLParticleSpray::Slot0c(uint) {
    UpdateParticleSprayOncePerFrame(&data);
    if (g_cvar_r_NoCull.integer_value) return 0;
    if (g_cvar_r_NoParticles.integer_value) return 1;
    ++g_particle_counters.sprays_added;
    OGLParticle* p = data.head;
    if (!p) return 0;
    OGLVec3 minvec, maxvec;
    float *mins = &minvec.flX, *maxs = &maxvec.flX;
    mins[0] = mins[1] = mins[2] = 99999;
    maxs[0] = maxs[1] = maxs[2] = -99999;
    if (data.primary.mode == 3 || data.primary.mode == 0 || data.primary.mode == 4) {
        for (; p; p = p->next) AddParticlePoint(p->origin, mins, maxs);
    } else {
        for (; p; p = p->next) {
            AddParticlePoint(p->origin, mins, maxs);
            AddParticlePoint(&p->history[0].flX, mins, maxs);
        }
    }
    if (active & 1) {
        OGLVec3 offset;
        float* origin = &offset.flX;
        float x = g_pCurrent_render_entity->origin[0];
        origin[1] = g_pCurrent_render_entity->origin[1];
        origin[2] = g_pCurrent_render_entity->origin[2];
        mins[0] += x;
        mins[1] += origin[1];
        mins[2] += origin[2];
        maxs[0] += x;
        maxs[1] += origin[1];
        maxs[2] += origin[2];
    }
    return IsBoundsOutsideViewFrustum(mins, maxs) != 0;
}
