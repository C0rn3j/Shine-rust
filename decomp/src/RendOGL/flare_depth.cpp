#include "ogl_lightmap.h"
#include "ogl_calls.h"
#include "ogl_cvars.h"
#include "ogl_view.h"
#include "ogl_flare.h"

struct OGLLightFlareInstance {
    uchar base[24];
    struct Occlusion {
        int frame;
        float transition;
        int visible, x, y;
        float depth, rgb[3];
        uchar tail[8];
    } views[8];
    float color[4], normal[3];
    int light_style, secondary_light_style;
    float fade_start, fade_end;
    void ComputeDepthOccludedSpriteColor(float*);
    struct Context {
        uchar prefix[8];
        OGLEffector* effect;
        uchar pad_0c[0x20];
        OGLSceneRenderEntry* entity;
    };
    int QueueDepthTestedSpriteIfVisible(OGLSceneRenderEntry*, OGLLightFlareElement*);
    void QueueLightFlareSpriteFromContext(Context*);
};
typedef char CheckFlareSize[sizeof(OGLLightFlareInstance) == 420 ? 1 : -1];

void OGLLightFlareInstance::QueueLightFlareSpriteFromContext(Context* context) {
    QueueDepthTestedSpriteIfVisible(context->entity, (OGLLightFlareElement*)context->effect->client_effect);
}

void OGLLightFlareInstance::ComputeDepthOccludedSpriteColor(float* rgba) {
    OGLRenderer* renderer = g_pActive_renderer;
    Occlusion* view = &views[renderer->view_pass_index];
    float depth;
    glReadPixels(view->x, view->y, 1, 1, 0x1902, 0x1406, &depth);
    depth = (depth - (renderer->depth_near)) / (renderer->depth_far - renderer->depth_near);
    float* projection = g_OGLViewState.projection_matrix;
    float z = projection[14] / ((2 * depth - 1) * projection[11] - projection[10]);
    float alpha;
    if (z - view->depth < 24) {
        if (!view->visible) {
            view->visible = 1;
            view->transition = g_OGLRenderFrameInput.scene_time - 0.001f;
        }
        alpha = (g_OGLRenderFrameInput.scene_time - view->transition) * g_cvar_r_CoronaFade.numeric_value;
    } else {
        if (view->visible) {
            view->visible = 0;
            view->transition = g_OGLRenderFrameInput.scene_time - 0.001f;
        }
        alpha = (float)(1.0 - (g_OGLRenderFrameInput.scene_time - view->transition) *
                       g_cvar_r_CoronaFade.numeric_value);
    }
    rgba[0] = view->rgb[0];
    rgba[1] = view->rgb[1];
    rgba[2] = view->rgb[2];
    rgba[3] = alpha;
    rgba[3] = rgba[3] < 0 ? 0 : rgba[3] < 1 ? rgba[3] : 1;
}
