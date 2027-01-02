#include "ogl_texture.h"
#include "ogl_programs.h"
#include "ogl_layer_cleanup.h"

extern "C" float g_flRender_scene_time;

void OGLTextureLayer::UpdateTextureLayerAnimatedFrame(OGLSceneRenderEntry* entity, int offset) {
    if (!animation || !animation->frame_time || !animation->first_texture) return;
    int frame = (int)((g_flRender_scene_time - entity->flStart_time) / animation->frame_time) + offset;
    if (frame < 0) {
        entity->flStart_time = g_flRender_scene_time;
        frame = 0;
    }
    if (animation->loop_enabled) frame %= animation->frame_count;
    OGLTextureInfo* texture = animation->first_texture;
    bool ended = false;
    for (; frame; --frame) {
        texture = texture->next_frame;
        if (!texture) {
            ended = true;
            break;
        }
    }
    if (!texture) {
        if (ended) entity->entity_kind = 1;
        current_texture = 0;
        return;
    }
    current_texture = texture;
}

void OGLTextureLayer::CopyTextureLayerDeep(OGLTextureLayer* dest) {
    *dest = *this;
    if (animation) {
        dest->animation = new OGLEffectorTextureSequence;
        OGLEffectorTextureSequence& target = *dest->animation;
        const OGLEffectorTextureSequence& src = *animation;
        target.first_texture = src.first_texture;
        target.map_name = src.map_name;
        target.random_start = src.random_start;
        target.frame_count = src.frame_count;
        target.loop_enabled = src.loop_enabled;
        target.frame_time = src.frame_time;
    }
    if (modifiers.count) {
        dest->modifiers.InitializeSized(modifiers.count);
        for (int i = 0; i < modifiers.count; ++i) {
            OGLTexCoordModifier* src = modifiers[i];
            switch (src->kind) {
#define COPY_MODIFIER(Type) { \
    Type* copy = new Type; \
    *copy = *(Type*)src; \
    dest->modifiers[i] = copy; \
    break; \
}
            case 1: COPY_MODIFIER(OGLTexCoordTransform)
            case 2: COPY_MODIFIER(OGLTexCoordWave)
            case 3:
            case 4: COPY_MODIFIER(OGLTexCoordPair)
            case 5: COPY_MODIFIER(OGLTexCoordPair)
            case 6: COPY_MODIFIER(OGLTexCoordWave)
            case 7: COPY_MODIFIER(OGLTexCoordPair)
#undef COPY_MODIFIER
            }
        }
    }
}

OGLHardwarePass::~OGLHardwarePass() {
    if (hardware_program) {
        delete hardware_program;
        hardware_program = 0;
    }
    for (int i = 0; i < entries.count; ++i) {
        OGLEffectorLayer& layer = entries[i];
        if (layer.alpha_gen_wave) {
            delete layer.alpha_gen_wave;
            layer.alpha_gen_wave = 0;
        }
        if (layer.rgb_gen_wave) {
            delete layer.rgb_gen_wave;
            layer.rgb_gen_wave = 0;
        }
        for (int j = 0; j < layer.texture_layers.count; ++j) delete layer.texture_layers[j];
        layer.texture_layers.Free();
    }
    entries.Free();
}

OGLEffectorHardwarePassEntry& OGLEffectorHardwarePassEntry::operator=(
        const OGLEffectorHardwarePassEntry& src) {
    OGLEffectorLayer::operator=(src);
    if (src.alpha_gen_wave) {
        alpha_gen_wave = new OGLEffectorWaveform;
        *alpha_gen_wave = *src.alpha_gen_wave;
    }
    if (src.rgb_gen_wave) {
        rgb_gen_wave = new OGLEffectorWaveform;
        *rgb_gen_wave = *src.rgb_gen_wave;
    }
    texture_layers.InitializeSized(0);
    if (src.texture_layers.count) {
        texture_layers.AppendNewTextureLayers(src.texture_layers.count);
        for (int i = 0; i < src.texture_layers.count; ++i)
            src.texture_layers.data[i]->CopyTextureLayerDeep(texture_layers[i]);
    }
    pixel_shader = src.pixel_shader;
    return *this;
}
