#include "ogl_texture.h"
#include "ogl_effector.h"
#include "ogl_shader_eval.h"
#include "ogl_tagged_new.h"
#include "ogl_cvars.h"

extern "C" {
extern OGLRenderer* g_pRenderer;
extern int g_nMax_normal_effectors;
}

OGLEffector* OGLEffectorManager::EffectorAllocate(int media_type, int slot) {
    int index;
    if (media_type == 7) {
        for (index = g_nCopy_effector_base; index < 2048; ++index)
            if (!g_effectorRegistry[index]) goto allocate;
        g_pEngine_import->methods->log(g_pEngine_import, 3, "MAX_COPY_EFFECTORS hit\n");
        return 0;
    } else {
        index = g_nEffector_count;
        if (index >= g_nMax_normal_effectors) {
            g_pEngine_import->methods->log(g_pEngine_import, 3, "MAX_EFFECTORS hit\n");
            return 0;
        }
        if (slot < 0) ++g_nEffector_count;
        else index = slot;
    }
allocate:
    OGLEffector* effect = new ("new SEffector") OGLEffector;
    if (!effect)
        g_pEngine_import->methods->fatal(g_pEngine_import, "CEffector::mfAlloc: Can't allocate effector %d\n",
                                        index);
    g_effectorRegistry[index] = effect;
    effect->index = index;
    switch (media_type) {
    case 5:
        if (g_cvar_r_MotModelRenderType.integer_value)
            effect->draw_routine = g_pRenderer->GetEffectorDrawRoutineByMode(0);
        else
            effect->draw_routine = g_pRenderer->GetEffectorDrawRoutineByMode(2);
        break;
    case 6: effect->draw_routine = g_pRenderer->GetEffectorDrawRoutineByMode(4); break;
    default: effect->draw_routine = g_pRenderer->GetEffectorDrawRoutineByMode(0); break;
    }
    effect->media_type = media_type;
    return effect;
}

int OGLEffector::SunFlaresUpdateStageFrames(OGLSceneRenderEntry* entity, float time) {
    if (client_effect) return client_effect->UpdateStages(this, entity, time);
    for (int i = 0; i < layers.count; ++i) {
        OGLEffectorLayer& layer = layers[i];
        for (int j = 0; j < layer.texture_layers.count; ++j) {
            OGLTextureLayer* map = layer.texture_layers[j];
            OGLEffectorTextureSequence* seq = map->animation;
            if (!seq || !seq->frame_time || !seq->first_texture) continue;
            int frame = (int)((time - entity->flStart_time) / seq->frame_time);
            if (seq->loop_enabled) frame %= seq->frame_count;
            else if (frame < 0) {
                entity->flStart_time = time;
                frame = 0;
            }
            OGLTextureInfo* texture = map->animation->first_texture;
            for (; frame; --frame) {
                texture = texture->next_frame;
                if (!texture) return 0;
            }
        }
    }
    return 1;
}
