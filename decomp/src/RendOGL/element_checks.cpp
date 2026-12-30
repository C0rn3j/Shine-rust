#include "ogl_smd.h"
#include "ogl_shader_eval.h"
#include "ogl_texture.h"

extern "C" {
extern int g_nPoly_blend_occluding_count[6];
int __cdecl ClassifySphereAgainstViewFrustum(float*, float);
}

int OGLRenderElementBase::CheckElementSphereOutsideFrustum(OGLSceneRenderEntry* entity) {
    ++g_nPoly_blend_occluding_count[2];
    return ClassifySphereAgainstViewFrustum(entity->origin, 100) == 2;
}

struct OGLPolyBlendRenderElement : OGLRenderElementBase {
    uint unknown_10[2];
    float width, height;
    int orient_count;
    void* orient[16];
    int rgb_style, alpha_style, sprite_type;
    float rgb_duration, alpha_duration, rgb_start, rgb_end, alpha_start, alpha_end;
    int CheckElementDistanceCutoff(OGLEffector*, OGLSceneRenderEntry*, float);
};
typedef char CheckPolyBlendSize[sizeof(OGLPolyBlendRenderElement) == 0x88 ? 1 : -1];

int OGLPolyBlendRenderElement::CheckElementDistanceCutoff(OGLEffector*, OGLSceneRenderEntry* entity,
                                                           float time) {
    if (rgb_duration && entity->flStart_time + rgb_duration < time) return 0;
    return 1;
}

int OGLRenderElementBase::ValidateEffectorTextureSequenceLinks(OGLEffector* effect,
                                                               OGLSceneRenderEntry* entity, float time) {
    for (int i = 0, count = effect->layers.count; i < count; ++i) {
        OGLEffectorLayer& layer = effect->layers[i];
        for (int j = 0; j < layer.texture_layers.count; ++j) {
            OGLEffectorTextureSequence* seq = layer.texture_layers[j]->animation;
            if (!seq || !seq->frame_time || !seq->first_texture) continue;
            int frame = (int)((time - entity->flStart_time) / seq->frame_time);
            OGLTextureInfo* texture = seq->first_texture;
            for (; frame; --frame) {
                texture = texture->next_frame;
                if (!texture) return 0;
            }
        }
    }
    return 1;
}

struct OGLFaceRenderElement : OGLRenderElementBase {
    struct Vertex {
        float position[3];
        uchar tail[20];
    };
    uint unknown_10[2];
    OGLPlane plane;
    void* surface;
    int vertex_count, index_count;
    Vertex* vertices;
    void* auxiliary;
    unsigned short* indices;
    int patch_width, unknown_48;
    void ComputeFaceRenderElementCenter(float*);
};
typedef char CheckFaceSize[sizeof(OGLFaceRenderElement) == 76 ? 1 : -1];

void OGLFaceRenderElement::ComputeFaceRenderElementCenter(float* out) {
    out[0] = out[1] = out[2] = 0;
    for (int i = 0; i < vertex_count; ++i) {
        out[0] += vertices[i].position[0];
        out[1] += vertices[i].position[1];
        out[2] += vertices[i].position[2];
    }
    float scale = 1.0f / vertex_count;
    out[0] *= scale;
    out[1] *= scale;
    out[2] *= scale;
}
