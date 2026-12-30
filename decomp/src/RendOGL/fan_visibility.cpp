#include "ogl_fan.h"
#include "ogl_effector.h"
#include "ogl_lightmap.h"
#include "ogl_shader_eval.h"
#include "ogl_scene_counters.h"
#include "ogl_render_key.h"

extern "C" {
extern int g_nQueued_3d_fan_count;
int __cdecl IsBoundsOutsideViewFrustum(float*, float*);
}

int OGLQueuedFan3D::CountAndTestBoundsOutsideFrustum(float* mins, float* maxs) {
    ++g_client_polygon_counters.tested;
    return IsBoundsOutsideViewFrustum(mins, maxs) != 0;
}

static inline int FindFogVolume(float* bounds) {
    OGLBspLightmapWorld* world = (OGLBspLightmapWorld*)g_pBsp_world;
    int result = 0;
    if (world->fog_volumes.count < 1) return 0;
    OGLBspFogVolume* fog = world->fog_volumes.data + 1;
    for (int i = 1; i < world->fog_volume_count; ++i, ++fog) {
        for (int j = 0; j < 3; ++j)
            if (bounds[j] > fog->bounds_max[j] || bounds[j + 3] < fog->bounds_min[j]) break;
        if (j == 3) {
            result = i;
            break;
        }
    }
    return result;
}

void OGLRenderer::CollectVisibleWorldAndSceneItems() {
    OccludeBspWorld();
    OccludeAndQueueSceneObjects();
    RenderQueuedBillboardsAndBeamQuads();
    for (int i = 0; i < g_nQueued_3d_fan_count; ++i) {
        OGLQueuedFan3D& fan = OGLQueuedFan3D::queue[i];
        float bounds[6];
        bounds[0] = bounds[1] = bounds[2] = 99999;
        bounds[3] = bounds[4] = bounds[5] = -99999;
        for (int j = 0; j < fan.vertex_count; ++j) {
            float* point = &fan.vertices[j].x;
            for (int k = 0; k < 3; ++k, ++point) {
                float value = *point;
                if (value < bounds[k]) bounds[k] = value;
                if (value > bounds[k + 3]) bounds[k + 3] = value;
            }
        }
        if (fan.CountAndTestBoundsOutsideFrustum(bounds, bounds + 3)) continue;
        int fog = FindFogVolume(bounds);
        uint index = g_render_key_queue_count++ & 0xffff;
        g_aRender_key_queue[index].key = fan.effector->render_sort_key | (fog << 1);
        g_aRender_key_queue[index].element = (uint)&fan;
    }
}
