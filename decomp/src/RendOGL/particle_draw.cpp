#include "ogl_texture.h"
#include "ogl_calls.h"
#include "ogl_scene_entry.h"

#include "ogl_particle.h"

extern "C" OGLEffectorLayer* g_pCurrent_batch_layers;

int OGLParticleSpray::UpdateStages(OGLEffector*, OGLSceneRenderEntry* entity, float) {
    if (entity->particle_emit_count && !data.head) return 0;
    return 1;
}

int OGLRenderer::RenderParticlePointsOrLines(OGLParticleSprayData* stage, int) {
    int restore = 0;
    g_pCurrent_batch_layers->texture_layers[0]->BindTextureLayerAndApplyTexgen(-1, -1);
    OpenGLApplyPackedRenderState(g_pCurrent_batch_layers->state_flags);
    if (stage->primary.mode == 0) {
        if (stage->primary.flags & 1) {
            restore |= 1;
            glEnable(0xb10);
            glHint(0xc51, 0x1100);
        }
        float size = stage->primary.size;
        if (!size) glPointSize(1);
        else {
            glPointSize(size);
            restore |= 2;
        }
    } else if (stage->primary.mode == 1) {
        if (stage->primary.flags & 1) {
            restore |= 4;
            glEnable(0xb20);
            glHint(0xc52, 0x1100);
        }
        float size = stage->primary.size;
        if (!size) glLineWidth(1);
        else {
            glLineWidth(size);
            restore |= 8;
        }
    }
    if (stage) {
        if (stage->head) {
            OGLParticle* particle = stage->head;
            if (stage->primary.mode == 1) glBegin(1);
            else glBegin(0);
            for (; particle; particle = particle->next) {
                if (stage->primary.mode == 1) {
                    glColor4fv(particle->previous_color);
                    glVertex3fv(&particle->history[0].flX);
                }
                glColor4fv(particle->color);
                glVertex3fv(particle->position);
            }
            glEnd();
        }
    } else return 0;
    if (restore & 1) glDisable(0xb10);
    if (restore & 2) glPointSize(1);
    if (restore & 4) glDisable(0xb20);
    if (restore & 8) glLineWidth(1);
    return 1;
}
