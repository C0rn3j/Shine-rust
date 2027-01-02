#include "ogl_view.h"
#include "ogl_fan.h"
#include "ogl_effector.h"
#include "ogl_lightmap.h"
#include "ogl_cvars.h"

extern "C" int g_nQueued_2d_fan_count;

extern "C" void __cdecl TransformPointToClipCoordinates(float* point, float* modelview,
                                                         float* projection, float* view, float* clip) {
    for (int i = 0; i < 4; ++i)
        view[i] = point[0] * modelview[i] + point[1] * modelview[i + 4] +
                  point[2] * modelview[i + 8] + modelview[i + 12];
    for (int j = 0; j < 4; ++j)
        clip[j] = view[0] * (projection[j]) + view[1] * (projection[j + 4]) +
                  view[2] * (projection[j + 8]) + view[3] * (projection[j + 12]);
}

extern "C" void __cdecl ProjectClipPointToViewport(float* clip, void*, float* normalized, float* out) {
    normalized[0] = clip[0] / clip[3];
    normalized[1] = clip[1] / clip[3];
    normalized[2] = (clip[2] + clip[3]) / (clip[2] + 2 * clip[3]);
    out[0] = (normalized[0] + 1.0f) * g_OGLViewState.viewport_width * 0.5;
    out[0] = (float)(int)(out[0] + 0.5);
    out[1] = (normalized[1] + 1.0f) * g_OGLViewState.viewport_height * 0.5;
    out[1] = (float)(int)(out[1] + 0.5);
    // Both components are rounded again after the initial conversion.
    out[0] = (float)(int)(out[0] + 0.5);
    out[1] = (float)(int)(out[1] + 0.5);
}

void OGLRendererBase::QueueTriangleFanFromVertices(int index, int count, OGLFanInputVertex2D* vertices) {
    if (g_nQueued_2d_fan_count >= 2048) return;
    OGLQueuedFan2D& fan = OGLQueuedFan2D::queue[g_nQueued_2d_fan_count];
    fan.effector = g_effectorRegistry[index];
    fan.vertex_count = (short)count;
    OGLFanStoredVertex2D* out = fan.vertices;
    for (int i = 0; i < count; ++i, ++out) {
        out->x = vertices[i].x;
        out->y = vertices[i].y;
        out->u = vertices[i].u;
        out->v = vertices[i].v;
        out->rgba = vertices[i].rgba;
    }
    uchar* indices = fan.indices;
    for (int j = 0; j < count - 2; ++j, indices += 3) {
        indices[0] = 0;
        indices[1] = (uchar)(j + 1);
        indices[2] = (uchar)(j + 2);
    }
    fan.index_count = (short)((count - 2) * 3);
    ++g_nQueued_2d_fan_count;
}

void OGLRenderer::DrawFrameViewportBorderRegions() {
    if (!g_OGLRenderFrameInput.viewport_x) return;
    OGLRectXYWH r;
    float color[4] = {0.988235f, 0.988235f, 0.988235f, 1};
    char* path = g_cvar_r_BorderTexture.string_value;
    int index = LoadTextureAndGetRegistryIndex(path, 0);
    r.x = r.y = 0;
    r.width = g_OGLRenderFrameInput.viewport_x;
    r.height = video_height;
    DrawTextureSubrectByRegistryIndex(index, &r, &r, color, 0);
    r.x = g_OGLRenderFrameInput.viewport_x + g_OGLRenderFrameInput.viewport_width;
    r.y = 0;
    r.width = video_width - r.x;
    r.height = video_height;
    DrawTextureSubrectByRegistryIndex(index, &r, &r, color, 0);
    r.x = g_OGLRenderFrameInput.viewport_x;
    r.y = 0;
    r.width = g_OGLRenderFrameInput.viewport_width;
    r.height = g_OGLRenderFrameInput.viewport_y;
    DrawTextureSubrectByRegistryIndex(index, &r, &r, color, 0);
    r.x = g_OGLRenderFrameInput.viewport_x;
    r.y = g_OGLRenderFrameInput.viewport_y + g_OGLRenderFrameInput.viewport_height;
    r.width = g_OGLRenderFrameInput.viewport_width;
    r.height = video_height - r.y;
    DrawTextureSubrectByRegistryIndex(index, &r, &r, color, 0);
}
