#include "ogl_particle.h"
#include "ogl_trace.h"

extern "C" {
extern OGLSceneRenderEntry* g_pCurrent_render_entity;
extern float g_aVec3_zero[3];
extern OGLVec3 g_afParticle_collision_pos;
}

static __forceinline float ProjectParticlePoint(const OGLVec3& p, const float* axis) {
    return p.flX * axis[0] + p.flY * axis[1] + p.flZ * axis[2];
}

int OGLParticleSpray::UpdateParticleAndHandleCollision(OGLParticle* p, OGLParticleSprayData* spray) {
    // Both loops index history slot zero relative to the position cursor.
    enum { historyFloats = sizeof(p->history) / sizeof(float) };
    if (!p) return 0;
    if (p->life_remaining > 0) {
        if (!p->pool_index)
            AdvanceParticleMotion(p, &spray->primary, 0);
        else
            AdvanceParticleMotion(p, &spray->secondary, 1);
        if (spray->collision_mode && !p->pool_index) {
            if (spray->collision_mode == 2) {
                float* origin = g_pCurrent_render_entity->origin;
                float x = origin[0], y = origin[1], z = origin[2];
                OGLVec3 plane(x + spray->plane_offset[0],
                              y + spray->plane_offset[1],
                              z + spray->plane_offset[2]);
                float distance = ProjectParticlePoint(plane, spray->plane_axis);
                OGLVec3 start(x + p->history[0].flX, y + p->history[0].flY, z + p->history[0].flZ);
                float* pos = p->position;
                OGLVec3 end;
                end.SetThreeWordComponents(x + pos[0], y + pos[1], z + pos[2]);
                float d0 = ProjectParticlePoint(start, spray->plane_axis) - distance;
                float d1 = ProjectParticlePoint(end, spray->plane_axis) - distance;
                if (d0 >= 0 && d1 <= 0) {
                    // This path interpolates back from the new local position.
                    if (d0 - d1 != 0) {
                        float fraction = (d0 - 0.1) / (d0 - d1);
                        for (int i = 0; i < 3; ++i)
                            pos[i] += (pos[i - historyFloats] - pos[i]) * fraction;
                    }
                    p->life_remaining = 0;
                    g_afParticle_collision_pos.CopyThreeWordsProcedural(*(OGLVec3*)pos);
                    for (int i = 0; i < spray->secondary_multiplier; ++i)
                        SpawnParticleFromPool(spray, &spray->secondary);
                }
            } else if (spray->collision_mode == 1) {
                OGLVec3 end;
                float x = g_pCurrent_render_entity->origin[0];
                end.flY = g_pCurrent_render_entity->origin[1];
                end.flZ = g_pCurrent_render_entity->origin[2];
                OGLVec3 start;
                OGLVec3 from(x + p->history[0].flX,
                             end.flY + p->history[0].flY,
                             end.flZ + p->history[0].flZ);
                start.flX = from.flX;
                start.flY = from.flY;
                start.flZ = from.flZ;
                float* pos = p->position;
                OGLVec3 to(x + pos[0], end.flY + pos[1], end.flZ + pos[2]);
                end.flX = to.flX;
                end.flY = to.flY;
                end.flZ = to.flZ;
                OGLTraceResult trace;
                trace = g_pfnEngine_trace(&start.flX, g_aVec3_zero, g_aVec3_zero, &end.flX,
                                          g_pCurrent_render_entity, 0x119);
                if (trace.fraction < .99f) {
                    for (int i = 0; i < 3; ++i)
                        pos[i] = pos[i - historyFloats] + (pos[i] - pos[i - historyFloats]) * trace.fraction;
                    p->life_remaining = 0;
                    g_afParticle_collision_pos.flX = pos[0];
                    g_afParticle_collision_pos.flY = pos[1];
                    g_afParticle_collision_pos.flZ = pos[2];
                    for (i = 0; i < spray->secondary_multiplier; ++i)
                        SpawnParticleFromPool(spray, &spray->secondary);
                }
            }
        }
        return 1;
    }
    // A hit sets life to zero; recycling happens on the next visit.
    if (p->life_remaining == 0) {
        if (p->previous) p->previous->next = p->next;
        else spray->head = p->next;
        if (p->next) p->next->previous = p->previous;
        p->next = (&free_head)[p->pool_index];
        (&free_head)[p->pool_index] = p;
        --(&spray->active)[p->pool_index];
    }
    return 0;
}
