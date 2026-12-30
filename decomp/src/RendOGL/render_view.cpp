#include "ogl_lightmap.h"
#include "ogl_view.h"
#include "ogl_calls.h"
#include "ogl_cvars.h"
#include "ogl_effector.h"

struct OGLSkyZoneRenderElement {
    uchar base[24];
    float origin[3];
    uchar unknown_24[40];
    void* pixels;
    struct Surface {
        uchar prefix[0x40];
        float origin[3];
    };
    int ActivateSkyZoneRenderElement(int, int, Surface*);
};

extern "C" {
OGLViewState g_OGLViewState, g_OGLSavedViewState;
OGLSkyZoneRenderElement* g_pActive_sky_zone_element;
int g_nView_vis_stamp, g_nView_leaf_stamp;
extern int DAT_204bd5e4;
}

int OGLSkyZoneRenderElement::ActivateSkyZoneRenderElement(int, int, Surface* surface) {
    origin[0] = surface->origin[0];
    origin[1] = surface->origin[1];
    origin[2] = surface->origin[2];
    g_pActive_sky_zone_element = this;
    return 0;
}

void OGLRenderer::RenderSecondaryViewWithSavedState() {
    try {
        OGLViewState saved = g_OGLViewState;
        OGLViewState sky = g_OGLViewState;
        sky.visibility_origin[0] = g_pActive_sky_zone_element->origin[0];
        sky.visibility_origin[1] = g_pActive_sky_zone_element->origin[1];
        sky.visibility_origin[2] = g_pActive_sky_zone_element->origin[2];
        sky.aOrigin[0] = g_pActive_sky_zone_element->origin[0];
        sky.aOrigin[1] = g_pActive_sky_zone_element->origin[1];
        sky.aOrigin[2] = g_pActive_sky_zone_element->origin[2];
        sky.flags |= 4;
        RenderViewAndCollectVisibleScene(&sky);
        g_OGLViewState = saved;
    } OGL_CATCH("CRender3DOpenGL::mfRenderSkyZone")
}

void OGLRenderer::RenderViewAndCollectVisibleScene(OGLViewState* view) {
    try {
        if (!g_pBsp_world && !(g_OGLRenderFrameInput.flags & 2))
            g_pEngine_import->methods->fatal(g_pEngine_import, "CRender3DOpenGL::mfRenderView: NULL world model");
        g_OGLViewState = *view;
        if (!(g_OGLViewState.flags & 5)) g_OGLSavedViewState = g_OGLViewState;
        int first = g_render_key_queue_count;
        ++g_nView_vis_stamp;
        ++g_nView_leaf_stamp;
        if (!(view->flags & 4)) SetPerspectiveProjectionAndViewport();
        ResetWorldTransformAndViewState();
        BuildViewFrustumSidePlanes();
        CollectVisibleWorldAndSceneItems();
        int last = g_render_key_queue_count;
        if (g_pActive_sky_zone_element && !(view->flags & 4) &&
            !g_cvar_r_SkyFlat.integer_value && DAT_204bd5e4)
            RenderSecondaryViewWithSavedState();
        RenderSortedSurfaceRange(first, last);
        if (g_cvar_r_SmoothDlights.integer_value) {
            glDisable(0xde1);
            glShadeModel(0x1d01);
            OpenGLApplyPackedRenderState(0x22);
            OGLDynamicLight* light = g_OGLRenderFrameInput.lights;
            for (int i = 0; i < g_OGLRenderFrameInput.light_count; ++i, ++light)
                if (!light->flags) DrawDynamicLightDebugMarker(light);
            glColor3f(1, 1, 1);
            glEnable(0xde1);
            OpenGLApplyPackedRenderState(0x100);
        }
    } OGL_CATCH("CRender3DOpenGL::mfRenderView")
}
