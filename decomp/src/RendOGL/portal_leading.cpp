#include "ogl_renderer.h"
#include "ogl_view.h"
#include "ogl_cvars.h"
#include "ogl_effector.h"
#include "ogl_shader_eval.h"

struct OGLLeadPortalSurface {
    uchar prefix[0x28];
    uint key;
};
struct OGLLeadPortalElement {
    uchar pad_00[4];
    int kind;
    uchar pad_08[0x24];
    OGLLeadPortalSurface* surface;
};
struct OGLLeadSortedSurface {
    uint key;
    OGLLeadPortalElement* element;
};
struct OGLLeadPortalEntry {
    OGLLeadPortalSurface* surface;
    int entity;
};
struct OGLLeadPortalGroup {
    uint key;
    int count;
    OGLLeadPortalSurface* surfaces[128];
    int entity;
    uchar tail[32];
};
typedef char CheckLeadPortalGroup[sizeof(OGLLeadPortalGroup) == 0x22c ? 1 : -1];

struct OGLLeadPortalRenderer : OGLRenderer {
    void GroupRenderSurfacesByKeyAndEntity(OGLLeadPortalEntry*, int*, OGLLeadPortalGroup*);
    int ProcessLeadingPortalSurfaces(OGLLeadSortedSurface* surfaces, int count);
};

// 0x2004b3a0: ProcessLeadingPortalSurfaces
int OGLLeadPortalRenderer::ProcessLeadingPortalSurfaces(OGLLeadSortedSurface* surfaces, int count) {
    int group_count = 0;
    try {
        OGLLeadPortalEntry candidates[1024];
        OGLLeadPortalGroup groups[8];
        OGLViewState saved;
        int i = 0;
        int n;
        if (g_cvar_r_NoPortals.integer_value) return 0;
        if (view_pass_index + 1 >= 4) return 0;
        n = 0;
        if (!g_cvar_r_PortalsRecursive.integer_value) {
            if (draw_special_entities) return 0;
        }
        if (!draw_special_entities) {
            for (; i < count; ++i) {
                uint key = surfaces[i].key;
                OGLEffector* effector = g_effectorRegistry.data[(key >> 7) & 0x7ff];
                int id = (key >> 18) & 0x3ff;
                int entity = id ? id : -1;
                if (effector->sort_order > 1) break;
                OGLLeadPortalElement* element = surfaces[i].element;
                if (element->kind == 1) {
                    candidates[n].surface = element->surface;
                    candidates[n].entity = entity;
                    ++n;
                }
            }
        } else {
            for (; i < count; ++i) {
                uint key = surfaces[i].key;
                OGLEffector* effector = g_effectorRegistry.data[(key >> 7) & 0x7ff];
                int id = (key >> 18) & 0x3ff;
                int entity = id ? id : -1;
                if (effector->sort_order > 1) break;
                OGLLeadPortalElement* element = surfaces[i].element;
                if (element->kind == 1) {
                    OGLLeadPortalSurface* surface = element->surface;
                    if (surface->key != *(uint*)draw_special_entities) {
                        candidates[n].surface = surface;
                        candidates[n].entity = entity;
                        ++n;
                    }
                }
            }
        }
        int processed = i;
        if (!n) return processed;
        saved = g_OGLViewState;
        for (i = 0; i < n; ++i)
            GroupRenderSurfacesByKeyAndEntity(&candidates[i], &group_count, groups);
        ++view_pass_index;
        portal_view_count += group_count;
        current_portal_view += group_count;
        for (i = 0; i < group_count; ++i) {
            OGLLeadPortalGroup* group = &groups[i];
            if (!RenderPortalViewAndSurfaces((int)group, (float*)&saved))
                --current_portal_view;
        }
        --view_pass_index;
        g_OGLViewState = saved;
        return processed;
    } OGL_CATCH("CRender3D::mfRenderPortals")
}
