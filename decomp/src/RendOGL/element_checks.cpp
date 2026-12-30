#include "ogl_smd.h"
#include "ogl_shader_eval.h"
#include "ogl_texture.h"
#include "ogl_lightmap.h"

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
    int CountOccludingPolyBlendAndReturnZero(OGLSceneRenderEntry*);
};
typedef char CheckPolyBlendSize[sizeof(OGLPolyBlendRenderElement) == 0x88 ? 1 : -1];

int OGLPolyBlendRenderElement::CountOccludingPolyBlendAndReturnZero(OGLSceneRenderEntry*) {
    ++g_nPoly_blend_occluding_count[0];
    return 0;
}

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
    uint light_mask, light_frame;
    OGLPlane plane;
    void* surface;
    int vertex_count, index_count;
    Vertex* vertices;
    void* auxiliary;
    unsigned short* indices;
    int patch_width, unknown_48;
    void ComputeFaceRenderElementCenter(float*);
    void CopyRenderElementPlane(OGLPlane*);
    void AccumulatePlaneIntersectingLightMask(uint);
    void AccumulateFaceRenderElementLightMask(uint);
};
typedef char CheckFaceSize[sizeof(OGLFaceRenderElement) == 76 ? 1 : -1];

void OGLFaceRenderElement::CopyRenderElementPlane(OGLPlane* out) {
    *out = plane;
}

void OGLFaceRenderElement::AccumulateFaceRenderElementLightMask(uint mask) {
    AccumulatePlaneIntersectingLightMask(mask);
}

void OGLFaceRenderElement::AccumulatePlaneIntersectingLightMask(uint mask) {
    for (int i = 0; i < g_OGLRenderFrameInput.light_count; ++i) {
        uint bit = 1u << i;
        if (!(mask & bit) || (light_mask & bit)) continue;
        OGLDynamicLight* light = &g_OGLRenderFrameInput.lights[i];
        float* p = light->world_position;
        float distance = p[0] * plane.normal[0] + p[1] * plane.normal[1]
                       + p[2] * plane.normal[2] - plane.distance;
        if (distance < -light->radius || distance > light->radius) mask &= ~bit;
    }
    light_mask |= mask;
}

struct OGLPatchCollisionMesh;
struct OGLPatchCollision {
    void TracePatchCollisionFacets(float, float*, float*, void*, OGLPatchCollisionMesh*, int);
    int TestBoxAgainstPatchCollision(float*, float*, OGLPatchCollisionMesh*, void*, void*);
};
extern "C" OGLPatchCollision DAT_2049c798;

struct OGLCurveRenderElement : OGLRenderElementBase {
    uchar pad_10[0x10];
    float mins[3], maxs[3], center[3], radius, center_copy[3], radius_copy;
    void* vertices;
    int width, height;
    float *row_errors, *column_errors;
    uint light_mask;
    OGLPatchCollisionMesh* collision_mesh;
    void TracePatchCollisionWrapper(float, float*, float*, void*, int);
    int TestBoxAgainstPatchWrapper(float*, float*, void*, void*);
    void AccumulateCurveIntersectingLightMask(uint);
    void AccumulateCurveRenderElementLightMask(uint);
};
typedef char CheckCurveSize[sizeof(OGLCurveRenderElement) == 116 ? 1 : -1];

void OGLCurveRenderElement::TracePatchCollisionWrapper(float fraction, float* start,
                                                       float* end, void* bounds, int flag) {
    DAT_2049c798.TracePatchCollisionFacets(fraction, start, end, bounds, collision_mesh, flag);
}

int OGLCurveRenderElement::TestBoxAgainstPatchWrapper(float* mins, float* maxs,
                                                     void* plane, void* depth) {
    return DAT_2049c798.TestBoxAgainstPatchCollision(mins, maxs, collision_mesh, plane, depth);
}

void OGLCurveRenderElement::AccumulateCurveRenderElementLightMask(uint mask) {
    AccumulateCurveIntersectingLightMask(mask);
}

void OGLCurveRenderElement::AccumulateCurveIntersectingLightMask(uint mask) {
    for (int i = 0; i < g_OGLRenderFrameInput.light_count; ++i) {
        uint bit = 1u << i;
        if (!(mask & bit) || (light_mask & bit)) continue;
        OGLDynamicLight* light = &g_OGLRenderFrameInput.lights[i];
        float* p = light->world_position;
        if (p[0] - light->radius > maxs[0] || p[0] + light->radius < mins[0] ||
            p[1] - light->radius > maxs[1] || p[1] + light->radius < mins[1] ||
            p[2] - light->radius > maxs[2] || light->radius + p[2] < mins[2])
            mask &= ~bit;
    }
    light_mask |= mask;
}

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
