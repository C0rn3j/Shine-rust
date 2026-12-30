#include "ogl_texture.h"
#include "ogl_calls.h"
#include "ogl_scene_entry.h"

struct OGLParticle {
    OGLParticle *previous, *next;
    float origin[3], history[8][3], position[3], velocity[3], movement_axis[3];
    float life_remaining, life_initial, color[4], previous_color[4], color_delta[4];
    int pool_index;
    float size, size_delta;
};
typedef char CheckParticle[sizeof(OGLParticle) == 220 ? 1 : -1];

// The stage pointer starts 24 bytes into the particle spray.
struct OGLParticleStage {
    uchar before_mode[0x6c];
    int mode;
    uint flags;
    uchar before_size[0x100 - 0x74];
    float size;
    uchar before_head[0x138 - 0x104];
    OGLParticle* head;
};

extern "C" OGLEffectorLayer* g_pCurrent_batch_layers;

struct OGLParticleSpray {
    uchar base[24];
    OGLParticleStage primary;
    uchar tail[0x170];
    int CheckParticleElementVisible(OGLEffector*, OGLSceneRenderEntry*, float);
};
typedef char CheckSpraySize[sizeof(OGLParticleSpray) == 708 ? 1 : -1];

int OGLParticleSpray::CheckParticleElementVisible(OGLEffector*, OGLSceneRenderEntry* entity, float) {
    if (entity->particle_emit_count && !primary.head) return 0;
    return 1;
}

int OGLRenderer::RenderParticlePointsOrLines(OGLParticleStage* stage, int) {
    int restore = 0;
    g_pCurrent_batch_layers->texture_layers[0]->BindTextureLayerAndApplyTexgen(-1, -1);
    OpenGLApplyPackedRenderState(g_pCurrent_batch_layers->state_flags);
    if (stage->mode == 0) {
        if (stage->flags & 1) {
            restore |= 1;
            glEnable(0xb10);
            glHint(0xc51, 0x1100);
        }
        float size = stage->size;
        if (!size) glPointSize(1);
        else {
            glPointSize(size);
            restore |= 2;
        }
    } else if (stage->mode == 1) {
        if (stage->flags & 1) {
            restore |= 4;
            glEnable(0xb20);
            glHint(0xc52, 0x1100);
        }
        float size = stage->size;
        if (!size) glLineWidth(1);
        else {
            glLineWidth(size);
            restore |= 8;
        }
    }
    if (!stage) return 0;
    OGLParticle* particle = stage->head;
    if (particle) {
        if (stage->mode == 1) glBegin(1);
        else glBegin(0);
        for (; particle; particle = particle->next) {
            if (stage->mode == 1) {
                glColor4fv(particle->previous_color);
                glVertex3fv(particle->history[0]);
            }
            glColor4fv(particle->color);
            glVertex3fv(particle->position);
        }
        glEnd();
    }
    if (restore & 1) glDisable(0xb10);
    if (restore & 2) glPointSize(1);
    if (restore & 4) glDisable(0xb20);
    if (restore & 8) glLineWidth(1);
    return 1;
}
